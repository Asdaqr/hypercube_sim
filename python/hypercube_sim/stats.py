"""Compute run statistics from the native hypercube simulator's round trace."""

from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass
from time import perf_counter
from typing import Protocol, TypedDict, cast

RouteFn = Callable[[int, int], int | None]


class NodeCongestion(TypedDict):
    queued_before: int
    waiting_after: int
    transmitted: int
    links: dict[int, int]


class RoundResult(TypedDict):
    tick: int
    hops: list[tuple[int, int, int]]
    delivered: list[int]
    congestion: dict[int, NodeCongestion]


class SimulationResult(TypedDict):
    complete: bool
    rounds_elapsed: int
    final_positions: list[int]
    delivery_ticks: list[int | None]
    rounds: list[RoundResult]


class _NativeSimulator(Protocol):
    def run(self, route_fn: RouteFn, *, max_rounds: int) -> SimulationResult: ...


@dataclass(frozen=True, slots=True)
class SimulationStats:
    total_rounds: int
    wall_time_seconds: float | None
    average_packet_rounds: float | None
    congestion_packet_rounds: int
    congested_rounds: int
    utilization_percent: float
    delivered_packets: int
    total_packets: int


def summarize(
    result: Mapping[str, object],
    *,
    dimension: int,
    wall_time_seconds: float | None = None,
) -> SimulationStats:
    """Summarize the mapping returned by Simulator.run.

    Average packet time uses delivered packets, including tick-zero deliveries.
    It is None when no packet arrived. A packet still queued after transmission
    contributes one packet-round of congestion for that round. A router counts
    toward utilization when it sends or receives a hop. Zero elapsed rounds
    give zero utilization.
    """
    if not 0 <= dimension <= 32:
        raise ValueError("dimension must be between 0 and 32")

    trace = cast(SimulationResult, result)
    total_rounds = trace["rounds_elapsed"]
    if total_rounds != len(trace["rounds"]):
        raise ValueError("rounds_elapsed must match the number of round records")

    delivered_packets = 0
    delivery_tick_sum = 0
    for tick in trace["delivery_ticks"]:
        if tick is not None:
            delivered_packets += 1
            delivery_tick_sum += tick

    congestion_packet_rounds = 0
    congested_rounds = 0
    active_node_rounds = 0
    for round_result in trace["rounds"]:
        waiting = sum(node["waiting_after"] for node in round_result["congestion"].values())
        congestion_packet_rounds += waiting
        congested_rounds += int(waiting > 0)

        active_nodes: set[int] = set()
        for _, source, destination in round_result["hops"]:
            active_nodes.add(source)
            active_nodes.add(destination)
        active_node_rounds += len(active_nodes)

    return SimulationStats(
        total_rounds=total_rounds,
        wall_time_seconds=wall_time_seconds,
        average_packet_rounds=(
            delivery_tick_sum / delivered_packets if delivered_packets else None
        ),
        congestion_packet_rounds=congestion_packet_rounds,
        congested_rounds=congested_rounds,
        utilization_percent=(
            100.0 * active_node_rounds / ((1 << dimension) * total_rounds)
            if total_rounds
            else 0.0
        ),
        delivered_packets=delivered_packets,
        total_packets=len(trace["delivery_ticks"]),
    )


def run_with_stats(
    *,
    dimension: int,
    packets: Sequence[tuple[int, int]],
    route_fn: RouteFn,
    max_rounds: int = 10_000,
) -> tuple[SimulationResult, SimulationStats]:
    """Run the simulator and time the native run, including its Python callback."""
    from .native import Simulator

    native_simulator = Simulator(dimension=dimension, packets=packets)
    # Maturin's generated stub describes the native result as a plain dict.
    simulator = cast(_NativeSimulator, cast(object, native_simulator))
    start = perf_counter()
    result = simulator.run(route_fn, max_rounds=max_rounds)
    elapsed = perf_counter() - start
    return result, summarize(result, dimension=dimension, wall_time_seconds=elapsed)
