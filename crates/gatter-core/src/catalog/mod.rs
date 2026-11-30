//! The kinds the kernel knows (rule `read`): the atoms and opaque kinds of `spec/atoms/`, and the
//! composites a document nests (rule `nest`).

mod atoms;

pub(crate) use atoms::STATUS;

use crate::document::{Composite, KindSignature, Ports};

/// How the kernel evaluates a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Behaviour {
    /// Conjunction of `a` and `b`, Kleene's strong rule over `tri`.
    And,
    /// Disjunction of `a` and `b`, Kleene's strong rule over `tri`.
    Or,
    /// Negation of `a`, keeping `unknown`.
    Not,
    /// Exclusive or of `a` and `b`; `unknown` when an input is.
    Xor,
    /// The input `sel` names passes on.
    Mux,
    /// `a op b` over an int or an enum.
    Compare,
    /// A total function given as a table.
    Map,
    /// A record from one input per field.
    Pack,
    /// One output per field of a record.
    Unpack,
    /// The first present input in priority order.
    Merge,
    /// A one-tick delay: the output is the state, the next state is the input.
    Register,
    /// Counts the ticks with `inc` true over `int<lo..hi>`, wrapping.
    Counter,
    /// Counts `n` ticks after the last `start` over `int<0..n>`.
    Timer,
    /// A Mealy machine over the parameters `states`, `initial` and `transitions`.
    Fsm,
    /// Behaviour tree: the status of the first child that is not `success`; compiled to an
    /// `fsm` (rule `sequence`).
    Sequence,
    /// Behaviour tree: the status of the first child that is not `failure`; compiled to an
    /// `fsm` (rule `fallback`).
    Fallback,
    /// Behaviour tree, k of n children; compiled to an `fsm` (rule `parallel`).
    Parallel,
    /// Behaviour tree, one child: `invert`, `retry` n or `timeout` n; compiled to an `fsm`
    /// whose state is a counter (rule `decorator`).
    Decorator,
    /// Behaviour tree leaf: a bool as a status; compiled to an `fsm` (rule `condition`).
    Condition,
    /// Behaviour tree leaf for work the host does; compiled to an `fsm` (rule `action`).
    Action,
    /// An enum value as a one-hot row or an index (rule `encode`).
    Encode,
    /// A tensor as an enum value: the argmax of a row, or an index (rule `decode`).
    Decode,
    /// A modelspec model with trained weights (rule `learned`), evaluated by the brain a host
    /// lifts (rule `evaluation`).
    Learned,
    /// A kind declared by its contract only (rule `opaque`): no evaluation rule; its outputs at
    /// a tick are those of the outcome its answer names (rule `oracle`).
    Opaque,
}

/// An atom kind the kernel can check and step: its signature and its behaviour.
#[derive(Clone, Debug, PartialEq)]
pub struct Kind {
    /// Name, parameters, ports, contract and absent policy.
    pub signature: KindSignature,
    /// How it is evaluated.
    pub behaviour: Behaviour,
}

/// A kind an instance may name: an atom, or an entry of the document's `composites`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KindRef<'a> {
    /// An atom.
    Atom(&'a Kind),
    /// The entry of `composites` at this index.
    Composite(usize, &'a Composite),
}

/// The kinds an instance may name: the atoms, then the composites of one document in their
/// order, each of which may instantiate only the atoms and the composites before it.
#[derive(Clone, Debug, PartialEq)]
pub struct Catalog {
    kinds: Vec<Kind>,
    composites: Vec<Composite>,
}

impl Catalog {
    /// The twenty-three atoms and the two opaque kinds of `spec/atoms/`, and no composite.
    pub fn atoms() -> Self {
        Self {
            kinds: atoms::all(),
            composites: Vec::new(),
        }
    }

    /// This catalog with `composites` added after its own, in their order.
    pub fn with_composites(mut self, composites: &[Composite]) -> Self {
        self.composites.extend_from_slice(composites);
        self
    }

    /// The atom kind named `name`.
    pub fn get(&self, name: &str) -> Option<&Kind> {
        self.kinds.iter().find(|kind| kind.signature.name == name)
    }

    /// Every atom kind, in the order they were added.
    pub fn kinds(&self) -> &[Kind] {
        &self.kinds
    }

    /// The composites, in their order.
    pub fn composites(&self) -> &[Composite] {
        &self.composites
    }

    /// The kind named `name` that an instance inside a composite which sees the first
    /// `visible` composites may name: an atom, or one of those composites.
    pub fn lookup(&self, name: &str, visible: usize) -> Option<KindRef<'_>> {
        if let Some(kind) = self.get(name) {
            return Some(KindRef::Atom(kind));
        }
        self.composites
            .iter()
            .take(visible)
            .enumerate()
            .find(|(_, composite)| composite.name == name)
            .map(|(index, composite)| KindRef::Composite(index, composite))
    }

    /// The declared input and output ports of the kind named `name`: an atom's as its
    /// declaration writes them, a composite's exposed ports with their types.
    pub fn declared_ports(&self, name: &str) -> Option<(Ports, Ports)> {
        match self.lookup(name, self.composites.len())? {
            KindRef::Atom(kind) => Some((
                kind.signature.inputs.clone(),
                kind.signature.outputs.clone(),
            )),
            KindRef::Composite(_, composite) => {
                Some((Ports::of(&composite.inputs), Ports::of(&composite.outputs)))
            }
        }
    }

    /// Adds the atom `kind`, replacing an atom of the same name.
    pub fn insert(&mut self, kind: Kind) {
        match self
            .kinds
            .iter_mut()
            .find(|known| known.signature.name == kind.signature.name)
        {
            Some(known) => *known = kind,
            None => self.kinds.push(kind),
        }
    }
}

impl Default for Catalog {
    fn default() -> Self {
        Self::atoms()
    }
}
