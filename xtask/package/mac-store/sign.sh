#!/bin/bash
# Signs the game for the Mac App Store on the Mac of the developer, with nothing but what every Mac has on board:
#
#   bash sign.sh TheSpade.provisionprofile
#
# Before that, once (developer.apple.com/account): the certificates "Apple Distribution" and "Mac Installer Distribution" with
# their keys in the keychain of this Mac, and a profile of the kind "Mac App Store Connect" for thespade.adventures.
# After it: Apple's app "Transporter", free in the Mac App Store, hands TheSpade-macos.pkg to App Store Connect.
#
# `cargo xtask mac-store --profile` does the same for whoever has Rust and the repository.
set -euo pipefail

name=thespade.adventures
folder=$(dirname "$0")
app="$folder/TheSpade Adventures.app"
stop() { echo "$1" >&2; exit 1; }

profile=${1-}
[ -f "$profile" ] || stop "Say with which profile: bash sign.sh TheSpade.provisionprofile"
content=$(security cms -D -i "$profile" | tr -d '\n\r\t')
who=$(sed -nE 's|.*<key>(com\.apple\.)?application-identifier</key> *<string>([^<]*)</string>.*|\2|p' <<< "$content")
team=${who%%.*}
[ "$who" = "$team.$name" ] || stop "This profile is for ${who:-no app}, and the game is called $name"
case $content in
  *"<key>ProvisionedDevices</key>"* | *"<key>ProvisionsAllDevices</key>"*)
    stop 'This profile is not for the store. It wants one of the kind "Mac App Store Connect"' ;;
esac

# The number of the certificate of a kind that belongs to the same team.
certificate() {
  security find-identity -v | sed -nE "s/^ *[0-9]+\) +([0-9A-F]+) +\"$1: .*\($team\)\"\$/\1/p" | head -n 1
}
missing() { stop "No certificate \"$1\" of the team $team with its key is in the keychain of this Mac"; }
distribution=$(certificate "Apple Distribution")
[ -n "$distribution" ] || missing "Apple Distribution"
# That is how a keychain calls it.
installer=$(certificate "3rd Party Mac Developer Installer")
[ -n "$installer" ] || missing "Mac Installer Distribution"

cat > "$folder/rights.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>com.apple.security.app-sandbox</key>
	<true/>
	<key>com.apple.application-identifier</key>
	<string>$team.$name</string>
	<key>com.apple.developer.team-identifier</key>
	<string>$team</string>
</dict>
</plist>
END
cp "$profile" "$app/Contents/embedded.provisionprofile"
# Files from the internet carry a mark, and Apple sends back a package in which any file has it.
xattr -cr "$app"
codesign --force --sign "$distribution" --entitlements "$folder/rights.plist" "$app"
codesign --verify --strict "$app"
productbuild --sign "$installer" --component "$app" /Applications "$folder/TheSpade-macos.pkg"
echo "Signed: $folder/TheSpade-macos.pkg. Now open Transporter, drop the file into it and press Deliver"
