//! What a mirror and the master send each other inside their channel:
//! `postcard`, as both are the same build of OpenPresenter. What the
//! playlist edits say is up to the operator; here they are bytes.

use crate::pairing::Refusal;
use serde::{Deserialize, Serialize};

/// What a mirror sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Request {
    /// A new mirror starts pairing: the master shows its name and the code
    /// until it pairs or leaves.
    Pairing {
        /// The name of the person at the mirror.
        name: String,
        /// Which build it is ([`super::this_build`]).
        build: String,
    },
    /// Pairs, giving the password (empty when none is needed).
    Pair {
        /// As in [`Request::Pairing`].
        name: String,
        /// The password typed.
        password: String,
    },
    /// A paired mirror signs in with its secret.
    SignIn {
        /// What it was given when it paired.
        secret: String,
        /// As in [`Request::Pairing`].
        name: String,
        /// As in [`Request::Pairing`].
        build: String,
    },
    /// Something for the master's operator, once signed in.
    Data(Vec<u8>),
}

/// What the master sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Reply {
    /// What a mirror may do here: sent first, and again when it changes,
    /// until it signs in.
    Options {
        /// Mirroring is on.
        allowed: bool,
        /// New mirrors may pair.
        new_devices: bool,
        /// New mirrors need the password.
        password: bool,
    },
    /// Paired: sign in with `secret` from now on.
    Paired {
        /// The mirror's secret.
        secret: String,
    },
    /// Signed in: data may flow.
    SignedIn,
    /// Not let in, or signed out. Only a wrong password leaves the
    /// connection open, to try again.
    Refused(Refusal),
    /// Something from the master's operator.
    Data(Vec<u8>),
}
