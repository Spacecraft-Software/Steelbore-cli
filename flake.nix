# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Steelbore CLI: the package and the development shell (PLAN P-009).
#
# This flake is the release toolchain pin (Standard §24.2): flake.lock freezes
# nixpkgs, and with it rustc. CI installs that same rustc by version number
# (RUST_TOOLCHAIN in .github/workflows/ci.yml). The MSRV, `rust-version` in
# Cargo.toml, is a separate figure with its own CI job. There is deliberately
# no rust-toolchain.toml: a rustup toolchain does not run on NixOS without an
# FHS loader (README, Compliance).
{
  description = "steelbore: one front door to Steelbore OS's own commands and the Spacecraft Software tools";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
    in
    {
      packages = forAllSystems (system: {
        default = nixpkgs.legacyPackages.${system}.callPackage ./packaging/default.nix { };
      });

      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          default = pkgs.mkShell {
            packages = [
              # The pinned release toolchain.
              pkgs.cargo
              pkgs.rustc
              pkgs.clippy
              pkgs.rustfmt
              pkgs.rust-analyzer
              # Supply-chain gates (Standard §24).
              pkgs.cargo-audit
              pkgs.cargo-deny
              # Licensing, Nix formatting and the repository tools.
              pkgs.reuse
              pkgs.nixfmt
              pkgs.git
              # scripts/check-skill-description.py.
              pkgs.python3
            ];
            # Reproducibility (Standard §25.3): mkShell otherwise bakes the
            # checkout path into every binary's RUNPATH.
            NIX_NO_SELF_RPATH = true;
            RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
          };
        }
      );

      checks = forAllSystems (system: {
        package = self.packages.${system}.default;
      });

      formatter = forAllSystems (system: nixpkgs.legacyPackages.${system}.nixfmt);
    };
}
