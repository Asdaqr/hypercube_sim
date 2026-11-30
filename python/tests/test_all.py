import pytest
import hypercube_sim


def test_sum_as_string():
    assert hypercube_sim.sum_as_string(1, 1) == "2"
