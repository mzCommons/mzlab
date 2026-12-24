// Ported from Attributio chem/registry.py, reglists/schema.py, vocab.py.
//! The data of the registry and regulatory-list packages (RG-xx): the vocabulary words and the typed readers of the versioned snapshots (registry, list
//! membership). Nothing here touches the network: the snapshots are text the caller reads.

pub mod amenability;
pub mod registry;
pub mod snapshot;
pub mod vocab;
