use std::collections::{BTreeMap, VecDeque};

pub(crate) type RouterId = u32;
pub(crate) type PacketId = usize;
type BitIndex = u8;
type Link = (RouterId, BitIndex);

#[derive(Clone)]
pub(crate) struct Engine {
    router_count: u64,
    positions: Vec<RouterId>,
    destinations: Vec<RouterId>,
    delivery_ticks: Vec<Option<u64>>,
    ready: Vec<PacketId>,
    link_queues: BTreeMap<Link, VecDeque<PacketId>>,
    remaining: usize,
    tick: u64,
}

pub(crate) struct Round {
    pub tick: u64,
    pub hops: Vec<(PacketId, RouterId, RouterId)>,
    pub delivered: Vec<PacketId>,
    pub congestion: BTreeMap<RouterId, NodeCongestion>,
}

#[derive(Default)]
pub(crate) struct NodeCongestion {
    pub queued_before: usize,
    pub waiting_after: usize,
    pub links: BTreeMap<BitIndex, usize>,
}

pub(crate) enum StepError<E> {
    Callback(E),
    InvalidHop {
        packet_id: PacketId,
        from: RouterId,
        to: RouterId,
    },
}

impl Engine {
    const MAX_DIMENSION: u8 = RouterId::BITS as u8;

    pub(crate) fn new(dimension: u8, packets: Vec<(RouterId, RouterId)>) -> Result<Self, String> {
        if dimension > Self::MAX_DIMENSION {
            return Err(format!("dimension must be at most {}", Self::MAX_DIMENSION));
        }

        let router_count = 1_u64 << dimension;
        let mut positions = Vec::with_capacity(packets.len());
        let mut destinations = Vec::with_capacity(packets.len());
        let mut delivery_ticks = Vec::with_capacity(packets.len());
        let mut ready = Vec::new();

        for (packet_id, (source, destination)) in packets.into_iter().enumerate() {
            if u64::from(source) >= router_count || u64::from(destination) >= router_count {
                return Err(format!(
                    "packet {packet_id} has an endpoint outside the cube: {source} -> {destination}"
                ));
            }

            positions.push(source);
            destinations.push(destination);
            if source == destination {
                delivery_ticks.push(Some(0));
            } else {
                delivery_ticks.push(None);
                ready.push(packet_id);
            }
        }

        Ok(Self {
            router_count,
            positions,
            destinations,
            delivery_ticks,
            remaining: ready.len(),
            ready,
            link_queues: BTreeMap::new(),
            tick: 0,
        })
    }

    pub(crate) fn tick(&self) -> u64 {
        self.tick
    }

    pub(crate) fn is_complete(&self) -> bool {
        self.remaining == 0
    }

    pub(crate) fn into_packet_data(self) -> (Vec<RouterId>, Vec<Option<u64>>) {
        (self.positions, self.delivery_ticks)
    }

    pub(crate) fn step<E>(
        &mut self,
        mut route: impl FnMut(PacketId, RouterId) -> Result<Option<RouterId>, E>,
    ) -> Result<Round, StepError<E>> {
        let mut requests = Vec::with_capacity(self.ready.len());
        let mut next_ready = Vec::new();

        // Validate all decisions before committing the round. Queued packets keep
        // their requested links and are skipped by the callback until they move.
        for &packet_id in &self.ready {
            let from = self.positions[packet_id];
            let Some(to) = route(packet_id, from).map_err(StepError::Callback)? else {
                next_ready.push(packet_id);
                continue;
            };

            let difference = from ^ to;
            if u64::from(to) >= self.router_count || !difference.is_power_of_two() {
                return Err(StepError::InvalidHop {
                    packet_id,
                    from,
                    to,
                });
            }

            let bit = difference.trailing_zeros() as BitIndex;
            requests.push(((from, bit), packet_id));
        }

        for (link, packet_id) in requests {
            self.link_queues
                .entry(link)
                .or_default()
                .push_back(packet_id);
        }

        let mut round = Round {
            tick: self.tick + 1,
            hops: Vec::with_capacity(self.link_queues.len()),
            delivered: Vec::new(),
            congestion: BTreeMap::new(),
        };

        self.link_queues.retain(|&(from, bit), queue| {
            let packet_id = queue.pop_front().expect("active link queue is empty");
            let waiting = queue.len();
            let queued = waiting + 1;
            let node = round.congestion.entry(from).or_default();
            node.queued_before += queued;
            node.waiting_after += waiting;
            node.links.insert(bit, queued);

            let to = from ^ (1_u32 << bit);
            self.positions[packet_id] = to;
            round.hops.push((packet_id, from, to));
            if to == self.destinations[packet_id] {
                self.delivery_ticks[packet_id] = Some(round.tick);
                self.remaining -= 1;
                round.delivered.push(packet_id);
            } else {
                next_ready.push(packet_id);
            }

            waiting > 0
        });

        // Packet IDs break ties among new requests made in the same round.
        next_ready.sort_unstable();
        self.ready = next_ready;
        self.tick = round.tick;
        Ok(round)
    }
}
