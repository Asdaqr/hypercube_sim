use crate::engine::{Engine, Round, RouterId, StepError};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::inspect::PyStaticExpr;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use pyo3::{Borrowed, type_hint_identifier, type_hint_subscript};

struct RouteFn<'py>(Bound<'py, PyAny>);

impl<'py> FromPyObject<'_, 'py> for RouteFn<'py> {
    type Error = PyErr;

    const INPUT_TYPE: PyStaticExpr = {
        const INT: PyStaticExpr = type_hint_identifier!("builtins", "int");

        type_hint_subscript!(
            type_hint_identifier!("typing", "Callable"),
            PyStaticExpr::List { elts: &[INT, INT] },
            <Option<RouterId> as IntoPyObject<'py>>::OUTPUT_TYPE
        )
    };

    fn extract(obj: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if !obj.is_callable() {
            return Err(PyTypeError::new_err("route_fn must be callable"));
        }
        Ok(Self(obj.to_owned()))
    }
}

/// Synchronous packet routing on an implicit hypercube of up to 32 dimensions.
#[pyclass(module = "hypercube_sim.native", frozen)]
pub(crate) struct Simulator {
    initial: Engine,
}

#[pymethods]
impl Simulator {
    /// Create a simulator from (source, destination) pairs in packet ID order.
    #[new]
    #[pyo3(signature = (*, dimension, packets))]
    fn new(dimension: u8, packets: Vec<(RouterId, RouterId)>) -> PyResult<Self> {
        let initial = Engine::new(dimension, packets).map_err(PyValueError::new_err)?;
        Ok(Self { initial })
    }

    /// Start a fresh run from the original packet sources.
    ///
    /// route_fn(packet_id, current_location) returns an adjacent router or None
    /// to wait for one round. It is called again after a hop or voluntary wait.
    /// A packet waiting in a link queue is served in FIFO order. Each directed
    /// link serves at most one packet per round.
    ///
    /// The result includes delivery_ticks and final_positions in packet ID
    /// order, plus complete, rounds_elapsed, and rounds. Packets already at
    /// their destinations have delivery tick 0. Undelivered packets have None.
    ///
    /// Each round contains tick, hops as (packet_id, source, destination),
    /// delivered packet IDs, and congestion keyed by source router. Congestion
    /// includes only routers with queued outgoing traffic in that round.
    #[pyo3(signature = (route_fn, *, max_rounds = 10_000))]
    fn run<'py>(
        &self,
        py: Python<'py>,
        route_fn: RouteFn<'py>,
        max_rounds: u64,
    ) -> PyResult<Bound<'py, PyDict>> {
        let mut engine = self.initial.clone();
        let rounds = PyList::empty(py);
        while !engine.is_complete() && engine.tick() < max_rounds {
            let round = engine
                .step(|packet_id, from| route_fn.0.call1((packet_id, from))?.extract())
                .map_err(|error| match error {
                    StepError::Callback(error) => error,
                    StepError::InvalidHop {
                        packet_id,
                        from,
                        to,
                    } => PyValueError::new_err(format!(
                        "route_fn returned {to} for packet {packet_id} at router {from}; \
                         expected an adjacent router in the cube or None"
                    )),
                })?;
            rounds.append(round_to_dict(py, round)?)?;
        }

        let result = PyDict::new(py);
        result.set_item("complete", engine.is_complete())?;
        result.set_item("rounds_elapsed", engine.tick())?;
        let (final_positions, delivery_ticks) = engine.into_packet_data();
        result.set_item("final_positions", final_positions)?;
        result.set_item("delivery_ticks", delivery_ticks)?;
        result.set_item("rounds", rounds)?;
        Ok(result)
    }
}

fn round_to_dict(py: Python<'_>, round: Round) -> PyResult<Bound<'_, PyDict>> {
    let congestion = PyDict::new(py);
    for (router, node) in round.congestion {
        let stats = PyDict::new(py);
        stats.set_item("queued_before", node.queued_before)?;
        stats.set_item("waiting_after", node.waiting_after)?;
        stats.set_item("transmitted", node.queued_before - node.waiting_after)?;

        // Each key is the bit flipped by that outgoing link. Its value is
        // the queue length after new requests enter and before transmission.
        let links = PyDict::new(py);
        for (bit, queued) in node.links {
            links.set_item(bit, queued)?;
        }
        stats.set_item("links", links)?;
        congestion.set_item(router, stats)?;
    }

    let result = PyDict::new(py);
    result.set_item("tick", round.tick)?;
    result.set_item("hops", round.hops)?;
    result.set_item("delivered", round.delivered)?;
    result.set_item("congestion", congestion)?;
    Ok(result)
}
