class Dotbat < Formula
  desc "A customizable, profile-driven terminal workstation"
  homepage "https://github.com/ghostfacethegreat/orrery"
  license "MIT"

  # HEAD-only until the first verified source release is tagged.
  head "https://github.com/ghostfacethegreat/orrery.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "install", "--path", ".", "--root", libexec

    # Runtime data the native binary reads relative to DOTBAT_ROOT:
    # configuration, application catalog, profiles and managed dotfiles.
    # (`lib` and `bin` keep the Python fallback available from the prefix.)
    libexec.install %w[assets config dotfiles lib scripts templates]
    (libexec/"bin").install "bin/dotbat" => "dotbat-python"

    (bin/"dotbat").write <<~EOS
      #!/bin/sh
      export DOTBAT_ROOT="#{libexec}"
      exec "#{libexec}/bin/dotbat" "$@"
    EOS
  end

  test do
    assert_match "dotbat 1.1.1", shell_output("#{bin}/dotbat --version")
    assert_match "dotbat doctor", shell_output("#{bin}/dotbat")
  end
end
