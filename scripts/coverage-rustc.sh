#!/bin/sh
# RUSTC_WORKSPACE_WRAPPER keeps coverage out of third-party crates such as Bevy.
exec "$@" -C instrument-coverage
