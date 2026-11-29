# Template for Casks/lokilog.rb in github.com/thom-ek/homebrew-tap.
# release.yml fills in @VERSION@ and @SHA256@ and pushes it on every stable release.
cask "lokilog" do
  version "@VERSION@"
  sha256 "@SHA256@"

  url "https://github.com/thom-ek/lokilog/releases/download/v#{version}/LokiLog_#{version}_universal.dmg"
  name "LokiLog"
  desc "Desktop log viewer for Grafana Loki"
  homepage "https://github.com/thom-ek/lokilog"

  livecheck do
    url :url
    strategy :github_latest
  end

  app "LokiLog.app"

  zap trash: [
    "~/Library/Application Support/com.unionnet.lokilog",
    "~/Library/Caches/com.unionnet.lokilog",
    "~/Library/Saved Application State/com.unionnet.lokilog.savedState",
    "~/Library/WebKit/com.unionnet.lokilog",
  ]
end
