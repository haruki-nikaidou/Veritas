{
  lib,
  makeRustPlatform,
  rustToolchain,
  protobuf,
  pkg-config,
  makeWrapper,
  aws-lc,
  zstd,
  ffmpeg-full,
}:

let
  rustPlatform = makeRustPlatform {
    cargo = rustToolchain;
    rustc = rustToolchain;
  };
  workspace = (lib.importTOML ../Cargo.toml).workspace.package;
in
rustPlatform.buildRustPackage {
  pname = "veritas-stream-agent";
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
    "stream-agent"
  ];

  nativeBuildInputs = [
    protobuf
    pkg-config
    makeWrapper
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

  # ffprobe checks a submitted file; ffmpeg splits it and takes its thumbnail.
  postFixup = ''
    wrapProgram $out/bin/stream-agent \
      --prefix PATH : ${lib.makeBinPath [ ffmpeg-full ]}
  '';

  # The tests need PostgreSQL, Redis and Iggy (docs/build-and-test.md).
  doCheck = false;

  meta = {
    description = "Veritas stream agent: packages videos submitted to the streaming platform as HLS";
    homepage = "https://github.com/haruki-nikaidou/Veritas";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "stream-agent";
  };
}
