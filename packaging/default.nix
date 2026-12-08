# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The Nix package (Standard §5.5). flake.nix builds it as packages.default;
# outside the flake, `nix-build -E 'with import <nixpkgs> { }; callPackage
# ./packaging/default.nix { }'` builds the same derivation.
{
  lib,
  rustPlatform,
}:

let
  workspace = (lib.importTOML ../Cargo.toml).workspace.package;
in
rustPlatform.buildRustPackage {
  pname = "steelbore";
  inherit (workspace) version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../clippy.toml
      ../README.md
      ../crates
      ../schemas
    ];
  };

  cargoLock.lockFile = ../Cargo.lock;

  # Run the suite in the dev profile. buildRustPackage tests in release by
  # default, where overflow checks and debug assertions are off; the canary
  # test would then fail, as Standard §3.2.2 intends it to.
  checkType = "debug";

  meta = {
    description = "One front door to Steelbore OS's own commands and the Spacecraft Software tools";
    homepage = workspace.homepage;
    license = lib.licenses.gpl3Plus;
    mainProgram = "steelbore";
    platforms = lib.platforms.linux;
  };
}
