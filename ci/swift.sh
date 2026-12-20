#!/usr/bin/env bash
# TEST6: use the pinned compiler, with the Apple SDK on macOS.
set -eu
version=6.4.2
matches_swift() {
  "$1" --version 2>/dev/null | grep -Eq 'Swift version 6[.]4[.]2([[:space:]]|$)'
}
case "${1:-}" in
  linux)
    if matches_swift swiftc; then
      exit 0
    fi
    if ! command -v swiftly >/dev/null 2>&1; then
      download_dir=$(mktemp -d)
      trap 'rm -rf "$download_dir"' 0
      curl --fail --location "https://download.swift.org/swiftly/linux/swiftly-$(uname -m).tar.gz" -o "$download_dir/swiftly.tar.gz"
      tar -xzf "$download_dir/swiftly.tar.gz" -C "$download_dir"
      "$download_dir/swiftly" init --assume-yes --skip-install --no-modify-profile --quiet-shell-followup
    fi
    # Swiftly generates a Bash env.sh, not a POSIX shell script.
    . "${SWIFTLY_HOME_DIR:-$HOME/.local/share/swiftly}/env.sh"
    post_install=$(mktemp)
    swiftly install "$version" --use --assume-yes --post-install-file "$post_install"
    if [ -s "$post_install" ]; then
      if [ "${RUNNER_ENVIRONMENT:-}" = github-hosted ]; then
        # Swiftly's dependency installer needs package-manager privileges on hosted CI.
        # The package index of the runner image can name versions that the mirrors no longer hold.
        sudo -n apt-get update
        sudo -n sh "$post_install"
      else
        sh "$post_install"
      fi
    fi
    rm -f "$post_install"
    matches_swift swiftc
    if [ -n "${GITHUB_PATH:-}" ]; then dirname "$(command -v swiftc)" >> "$GITHUB_PATH"; fi
    ;;
  macos)
    current=$(xcode-select -p)
    for developer in "$current" /Applications/Xcode*.app/Contents/Developer; do
      compiler="$developer/Toolchains/XcodeDefault.xctoolchain/usr/bin/swiftc"
      if [ -x "$compiler" ] && matches_swift "$compiler"; then
        sudo xcode-select -s "$developer"
        xcrun --sdk macosx --show-sdk-path
        xcrun swiftc --version
        exit 0
      fi
    done
    echo "TEST6 requires an installed Xcode with Swift $version and the Apple SDK; none was found." >&2
    exit 1
    ;;
  *) echo 'usage: ci/swift.sh linux|macos' >&2; exit 2 ;;
esac
