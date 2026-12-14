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
  pname = "veritas-app-server";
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
      # Embedded by manage-tool.
      ../migrations
      # The query! macros check against it instead of a database.
      ../.sqlx
    ];
  };

  cargoLock.lockFile = ../Cargo.lock;

  cargoBuildFlags = [
    "--package"
    "app-server"
    "--package"
    "manage-tool"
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

  # The tests need PostgreSQL, Redis and Iggy (docs/build-and-test.md).
  doCheck = false;

  meta = {
    description = "Veritas app-server, with manage-tool beside it";
    homepage = "https://github.com/haruki-nikaidou/Veritas";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "app-server";
  };
}
