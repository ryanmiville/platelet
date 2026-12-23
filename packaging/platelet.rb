# The Homebrew cask, `brew install --cask ryanmiville/tap/platelet`: scripts/release.sh fills in
# the version and the checksum and puts it in the tap's Casks/. It installs beside the Rust rymi.
cask "platelet" do
  version "@VERSION@"
  sha256 "@SHA256@"

  url "https://github.com/ryanmiville/rymi-notes/releases/download/platelet-v#{version.csv.first}-#{version.csv.second}/platelet.zip"
  name "Platelet"
  desc "Quick Markdown notes in a floating window, with Vim keys"
  homepage "https://github.com/ryanmiville/rymi-notes"

  depends_on arch: :arm64
  depends_on macos: ">= :ventura"

  app "Platelet.app"
  binary "#{appdir}/Platelet.app/Contents/MacOS/platelet"

  # The app is signed ad hoc: without this macOS refuses its first start.
  postflight do
    system_command "/usr/bin/xattr",
                   args: ["-dr", "com.apple.quarantine", "#{appdir}/Platelet.app"]
  end

  uninstall quit: "app.platelet.Platelet"

  zap trash: "~/Library/Application Support/platelet"
end
