{
  lib,
  makeRustPlatform,
  rustToolchain,
  protobuf,
  pkg-config,
  aws-lc,
  zstd,
}:

let
  rustPlatform = makeRustPlatform {
    cargo = rustToolchain;
    rustc = rustToolchain;
  };
  workspace = (lib.importTOML ../Cargo.toml).workspace.package;
in
rustPlatform.buildRustPackage {
  pname = "veritas-torrent-agent";
  inherit (workspace) version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../bin
      ../lib
      ../modules
      ../proto
      # Cargo loads every member of the workspace, and manage-tool embeds
      # these.
      ../migrations
      ../.sqlx
    ];
  };

  cargoLock.lockFile = ../Cargo.lock;

  cargoBuildFlags = [
    "--package"
    "torrent-agent"
  ];

  nativeBuildInputs = [
    protobuf
    pkg-config
  ];
  # nixpkgs makes the -sys crates link the system libraries instead of
  # building their bundled copies.
  buildInputs = [
    aws-lc
    zstd
  ];

  env = {
    SQLX_OFFLINE = "true";
    PROTOC = lib.getExe protobuf;
  };

  # The tests need PostgreSQL, Redis and Meilisearch (docs/build-and-test.md).
  doCheck = false;

  meta = {
    description = "Veritas torrent agent: links one qBittorrent to the torrent manager";
    homepage = "https://github.com/haruki-nikaidou/Veritas";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "torrent-agent";
  };
}
