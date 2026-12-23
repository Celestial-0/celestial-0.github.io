+++
title = "Bown"
slug = "bown"
weight = 1
description = "A GPUI-centered Rust toolkit whose current CLI prepares and verifies unsigned Windows x64 release candidates from prebuilt application files."

[extra]
id = "bown"
legacy_id = "01-bown-windows-gpui-release-preparation"
number = "01"
card_number = "00"
subtitle = "Windows x64 Release Preparation"
period = "Current"
status = "Source-installable · v0.0.1"
group = "selected"
category = "rust / GPUI tooling"
image = "images/projects/bown.svg"
image_alt = "Bown CLI workflow: initialize explicit TOML configuration, package prebuilt Windows x64 files into an unsigned ZIP, then verify its JSON inventory"
primary_link = ""
stack = "Rust 2024 · Cargo · Clap · Serde · TOML · JSON · SHA-256 · ZIP · Windows MSVC"
links = []
+++

Bown is a GPUI-centered toolkit for applications and ecosystem components. Its current `bown` CLI prepares release candidates from a prebuilt Windows x64 application: `init` creates TOML configuration from explicit inputs, `package` bundles declared files into an unsigned ZIP with a separate JSON inventory, and `verify` checks the archive and payload bytes without extracting or executing them.

The current scope is local, unsigned release preparation and integrity checking. Version 0.0.1 is installable from source, with fresh Bown validation pending and no published binary or crate.
