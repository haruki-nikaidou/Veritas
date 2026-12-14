{
  description = "Veritas: an all-in-one homelab for families";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    # The toolchain rust-toolchain.toml pins, which nixpkgs may not have yet.
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          f (
            import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            }
          )
        );
    in
    {
      packages = forAllSystems (
        pkgs:
        let
          app-server = pkgs.callPackage ./nix/app-server.nix {
            rustToolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          };
          dashboard = pkgs.callPackage ./nix/dashboard.nix { };
        in
        {
          inherit app-server dashboard;
          default = pkgs.symlinkJoin {
            name = "veritas-${app-server.version}";
            paths = [
              app-server
              dashboard
            ];
          };
        }
      );
    };
}
