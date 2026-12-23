# The Homebrew cask, `brew install --cask ryanmiville/tap/rymi-blood`: scripts/release.sh fills in
# the version and the checksum and puts it in the tap's Casks/. It installs beside the Rust rymi.
cask "rymi-blood" do
  version "@VERSION@"
  sha256 "@SHA256@"

  url "https://github.com/ryanmiville/rymi-notes/releases/download/blood-v#{version.csv.first}-#{version.csv.second}/rymi-blood.zip"
  name "Rymi Blood"
  desc "Quick Markdown notes in a floating window, with Vim keys"
  homepage "https://github.com/ryanmiville/rymi-notes"

  depends_on arch: :arm64
  depends_on macos: ">= :ventura"

  app "Rymi Blood.app"
  binary "#{appdir}/Rymi Blood.app/Contents/MacOS/rymi-blood"

  # The app is signed ad hoc: without this macOS refuses its first start.
  postflight do
    system_command "/usr/bin/xattr",
                   args: ["-dr", "com.apple.quarantine", "#{appdir}/Rymi Blood.app"]
  end

  uninstall quit: "app.rymi.Rymi-blood"

  zap trash: "~/Library/Application Support/rymi-blood"
end
