class Dotbat < Formula
  desc "A customizable, profile-driven macOS terminal workstation"
  homepage "https://github.com/ghostfacethegreat/orrery"
  license "MIT"

  # HEAD-only until the first verified source release is tagged.
  head "https://github.com/ghostfacethegreat/orrery.git", branch: "main"

  depends_on "python@3.12"

  def install
    libexec.install Dir["*"]

    python = Formula["python@3.12"].opt_bin/"python3"
    (bin/"dotbat").write <<~EOS
      #!/bin/sh
      export ORRERY_ROOT="#{libexec}"
      export PYTHONPATH="#{libexec}/lib${PYTHONPATH:+:$PYTHONPATH}"
      exec "#{python}" -m orrery "$@"
    EOS
  end

  test do
    assert_match "dotbat", shell_output("#{bin}/dotbat --help")
    assert_match "1.1.0", shell_output("#{bin}/dotbat --version")
  end
end
