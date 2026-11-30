mod binding;
mod engine;

use pyo3::prelude::*;

#[pymodule]
#[pyo3(module = "hypercube_sim")]
mod native {
    #[pymodule_export]
    use super::binding::Simulator;
}
