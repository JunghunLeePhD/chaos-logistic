class ChaosLogistic < Formula
  desc "Rust simulation, animation exporter, and interactive GUI for the chaotic Logistic Map"
  homepage "https://github.com/JunghunLeePhD/chaos-logistic"
  version "1.0.3"
  license "MIT"

  # Updated automatically by .github/workflows/release.yml on tagged releases.
  # Supports building from source via `brew install --HEAD` or prebuilt release tarballs.
  head "https://github.com/JunghunLeePhD/chaos-logistic.git", branch: "main"

  on_macos do
    on_arm do
      url "https://github.com/JunghunLeePhD/chaos-logistic/releases/download/v1.0.3/chaos-logistic-v1.0.3-aarch64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_RELEASE_SHA256"
    end
    on_intel do
      url "https://github.com/JunghunLeePhD/chaos-logistic/releases/download/v1.0.3/chaos-logistic-v1.0.3-x86_64-apple-darwin.tar.gz"
      sha256 "REPLACE_WITH_RELEASE_SHA256"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/JunghunLeePhD/chaos-logistic/releases/download/v1.0.3/chaos-logistic-v1.0.3-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "REPLACE_WITH_RELEASE_SHA256"
    end
  end

  depends_on "rust" => :build if build.head?

  def install
    if build.head?
      system "cargo", "install", *std_cargo_args
    else
      bin.install "chaos-logistic"
      doc.install "README.md"
    end
  end

  test do
    assert_match "chaos-logistic", shell_output("#{bin}/chaos-logistic --help")
    system "#{bin}/chaos-logistic", "--batch", "--output", testpath/"out", "--frames", "2", "--iterations", "5"
    assert_predicate testpath/"out/frames_cobweb/frame_0000.ppm", :exist?
  end
end
