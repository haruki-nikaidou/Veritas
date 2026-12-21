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
          rustToolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          app-server = pkgs.callPackage ./nix/app-server.nix { inherit rustToolchain; };
          dashboard = pkgs.callPackage ./nix/dashboard.nix { };
          torrent-manager = pkgs.callPackage ./nix/torrent-manager.nix {
            inherit (dashboard) bunDeps;
          };
          bookkeeping = pkgs.callPackage ./nix/bookkeeping.nix { inherit (dashboard) bunDeps; };
          home-agent = pkgs.callPackage ./nix/home-agent.nix { inherit (dashboard) bunDeps; };
          stream = pkgs.callPackage ./nix/stream.nix { inherit (dashboard) bunDeps; };
          # Runs beside qBittorrent, not with the rest: not part of `default`.
          torrent-agent = pkgs.callPackage ./nix/torrent-agent.nix { inherit rustToolchain; };
          # Runs beside ffmpeg and the media, not with the rest: not part of `default`.
          ai-background-task-runner = pkgs.callPackage ./nix/ai-background-task-runner.nix {
            inherit rustToolchain;
          };
          # Runs beside ffmpeg, not with the rest: not part of `default`.
          stream-agent = pkgs.callPackage ./nix/stream-agent.nix { inherit rustToolchain; };
        in
        {
          inherit
            app-server
            dashboard
            torrent-manager
            bookkeeping
            home-agent
            stream
            torrent-agent
            ai-background-task-runner
            stream-agent
            ;
          default = pkgs.symlinkJoin {
            name = "veritas-${app-server.version}";
            paths = [
              app-server
              dashboard
              torrent-manager
              bookkeeping
              home-agent
              stream
            ];
          };
        }
      );
    };
}
