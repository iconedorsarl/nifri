# Homebrew cask template, filled at release: the Release workflow sets `version`
# and `sha256` (the SHA-256 of Nifri-macOS.dmg as listed in SHA256SUMS) and
# attaches the filled nifri.rb to the release. The zero placeholder below
# never matches a real download, so an unfilled cask fails closed.
cask "nifri" do
  version "0.0.0"
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"

  url "https://github.com/iconedorsarl/nifri/releases/download/v#{version}/Nifri-macOS.dmg",
      verified: "github.com/iconedorsarl/nifri/"
  name "Nifri"
  desc "Open-source voice and screen agent that clicks and types in your apps"
  homepage "https://iconedorsarl.github.io/nifri/"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on arch: :arm64
  depends_on macos: ">= :sonoma"

  app "Nifri.app"

  zap trash: [
    "~/.config/nifri",
    "~/.nifri",
    "~/Library/Application Support/Nifri",
    "~/Library/Logs/Nifri",
    "~/Library/Preferences/ai.nifri.app.plist",
  ]

  caveats <<~EOS
    Nifri is not notarized yet. The first time you open it, macOS blocks it:
    open System Settings > Privacy & Security and click Open Anyway.
  EOS
end
