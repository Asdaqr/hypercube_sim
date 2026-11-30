from _typeshed import SupportsGetItem
from typing import Callable, SupportsIndex, final

__all__ = ["Simulator"]

@final
class Simulator:
    """
    Synchronous packet routing on an implicit hypercube of up to 32 dimensions.
    """
    def __new__(cls, /, *, dimension: SupportsIndex, packets: SupportsGetItem[int, tuple[SupportsIndex, SupportsIndex]]) -> Simulator:
        """
        Create a simulator from (source, destination) pairs in packet ID order.
        """
    def run(self, /, route_fn: Callable[[int, int], int | None], *, max_rounds: SupportsIndex = 10000) -> dict:
        """
        Start a fresh run from the original packet sources.

        route_fn(packet_id, current_location) returns an adjacent router or None
        to wait for one round. It is called again after a hop or voluntary wait.
        A packet waiting in a link queue is served in FIFO order. Each directed
        link serves at most one packet per round.

        The result includes delivery_ticks and final_positions in packet ID
        order, plus complete, rounds_elapsed, and rounds. Packets already at
        their destinations have delivery tick 0. Undelivered packets have None.

        Each round contains tick, hops as (packet_id, source, destination),
        delivered packet IDs, and congestion keyed by source router. Congestion
        includes only routers with queued outgoing traffic in that round.
        """
