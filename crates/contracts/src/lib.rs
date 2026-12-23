//! `ts_contracts` (engine): shared components, events, states and system sets.
//!
//! Every engine crate depends on this crate and never on a sibling engine crate (plan section 6.2). Through `ts_unify` it also
//! gives all of them the same third-party features, so the engine compiles once.
