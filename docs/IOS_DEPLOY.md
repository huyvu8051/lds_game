# Deploying Unreal to an iPhone, on macOS

Six things went wrong between installing UE 5.8 and watching a build land on
the device. None of them were Unreal: they are the Apple toolchain, and the
next project will meet them in the same order.

Each section is the symptom as it appeared, the real cause, and a command
that settles it -- because four of these six produced a confident wrong
diagnosis first, including from the directory listing that looked right.

Verified on UE 5.8, Xcode 26.6, iOS SDK 26.5, iPhone 14 Pro Max, free
personal team.

## The order to do it in

1. Install the iOS target platform from the launcher, not just the engine.
2. Add an Apple ID in Xcode.
3. Set Team ID and bundle prefix in Project Settings.
4. Keep the project out of iCloud.

Three and four can be done any time. One and two cannot be skipped, and
nothing downstream works without them.

---

## 1. "The platform's Sdk status was not returned from Turnkey"

The editor shows this where the iOS SDK status should be, and the Platforms
menu offers nothing useful.

**Cause: the iOS target platform was never installed.** The engine installs
without it unless it is ticked in the launcher, and the launcher does not
warn.

What made this hard is that `Engine/Platforms/IOS` *exists* either way:

```sh
du -sh "/Users/Shared/Epic Games/UE_5.8/Engine/Platforms/IOS"
# 8.0K  -> a stub. Not installed.
```

Eight kilobytes holding one `Plugins/Animation` folder. The directory being
there is not the test. The test is:

```sh
ls "/Users/Shared/Epic Games/UE_5.8/Engine/Binaries/IOS"
```

Missing means not installed. And the authoritative answer comes from the
tool the editor itself asks:

```sh
cd "/Users/Shared/Epic Games/UE_5.8/Engine/Build/BatchFiles"
./RunUAT.sh Turnkey -command=VerifySdk -platform=IOS \
  -project="/path/to/Project.uproject"
```

Not installed:

```
Platform(s) and/or device(s) needed for VerifySdk command.
```

That reads like a bad argument and is not: UE does not have `IOS` among its
platforms, so the argument matches nothing. Installed:

```
IOS: (Status=Valid, MinAllowed_Sdk=15.2.0, MaxAllowed_Sdk=27.9.0,
      Current_Sdk=26.6, Flags="InstalledSdk_ValidVersionExists")
```

**Fix:** Epic Games Launcher → Unreal Engine → Library → the arrow beside
**Launch** on UE 5.8 → **Options** → tick **iOS, tvOS and iPadOS Support** →
Apply. A few GB.

## 2. "Automatic Signing" cannot be ticked

The checkbox in Project Settings → Platforms → iOS is greyed out, and no
amount of filling in the fields around it helps.

**Cause: it is disabled on macOS by design, in UE 5.8.** From
`IOSRuntimeSettings.h`:

```cpp
meta = (EditCondition = "!MacTargetPlatform.XcodeProjectSettings.ShouldDisableIOSSettings")
bool bAutomaticSigning;
```

and `XcodeProjectSettings.h`:

```cpp
static bool ShouldDisableIOSSettings()
{
#if PLATFORM_MAC
    return true;
#else
    return false;   // on PC, building through a remote Mac, these still apply
#endif
}
```

Beside it: `UE_DEPRECATED(5.8, "Modern Xcode is now the only option.")`.
Xcode does the signing now, not UnrealBuildTool, so there is nothing left
for that checkbox to switch.

**Fix:** use **Project Settings → Platforms → Xcode Projects** instead. Two
fields matter: *Apple Dev Account Team ID* and *Bundle ID Prefix*.

## 3. The Team ID is not the number in the brackets

```sh
security find-identity -v -p codesigning
# "Apple Development: you@example.com (3MK4Q54N65)"
```

That bracketed code is the **certificate's** identifier. Using it as the
Team ID fails later, in a way that blames the bundle ID.

The Team ID is the certificate's **OU** field:

```sh
security find-certificate -c "Apple Development: you@example.com (XXXXXXXXXX)" -p \
  | openssl x509 -noout -subject
```

```
/UID=2B3JWJWLYB/CN=Apple Development: ... (3MK4Q54N65)/OU=GNNA6PH896/O=Huy Vu/C=US
         ^ user                  ^ certificate            ^ TEAM ID
```

Three ten-character codes in one line, and only the third one is wanted.

## 4. "No Accounts: Add a new account in Accounts settings"

The build gets as far as Xcode, builds the dependency graph, runs clang
against `iPhoneOS26.5.sdk`, and then stops.

**Cause: a signing certificate in the keychain is not an account.** Xcode
needs an Apple ID to *request* a provisioning profile; the certificate only
lets it use one it already has.

**Fix:** Xcode → Settings → Accounts → **+** → Apple ID.

Verify -- and note the obvious key is the wrong one on Xcode 26:

```sh
defaults read com.apple.dt.Xcode IDEProvisioningTeams
# "does not exist" even when the account is there

defaults read com.apple.dt.Xcode IDEProvisioningTeamByIdentifier
# {  "B4E0F521-..." = ( { teamID = GNNA6PH896;
#                         teamName = "Huy Vu (Personal Team)";
#                         isFreeProvisioningTeam = 1; } ); }
```

Xcode writes its preferences on quit, so a reading taken while it is open
can be stale.

## 5. "No profiles for 'com.you.other.project' were found"

The bundle ID in the error has a stray component in the middle.

**Cause: *Bundle ID Prefix* is a prefix.** UE appends the project name to
it. Putting `com.you.myproject` there yields
`com.you.myproject.actualproject`, which matches no profile and reads like a
signing failure.

**Fix:** the prefix is the prefix alone -- `com.you` -- and UE makes
`com.you.actualproject`. In `Config/DefaultEngine.ini`:

```ini
[/Script/MacTargetPlatform.XcodeProjectSettings]
CodeSigningPrefix=com.you
CodeSigningTeam=GNNA6PH896
```

Edit that file only while the editor is **closed**. UE holds config in
memory and writes it on exit, so a file edited under a running editor is
overwritten.

Apple allows ten new app IDs per seven days on a free account, so do not
churn through bundle IDs experimenting.

## 6. "resource fork, Finder information, or similar detritus not allowed"

`codesign` is finally invoked with the right identity, and refuses the
bundle.

**Cause: the project is in `~/Documents`, which iCloud Drive syncs.** iCloud
tags files with extended attributes, and `codesign` rejects
`com.apple.FinderInfo`.

```sh
xattr -r "Binaries/IOS/YourApp.app" | sed 's/^.*: //' | sort | uniq -c
#  21 com.apple.provenance
#   3 com.apple.fileprovider.fpfs#P     <- iCloud
#   3 com.apple.FinderInfo              <- what codesign refuses
```

Confirm iCloud is the source rather than guessing:

```sh
brctl status | grep -i documents
```

**The one-off fix** clears them and lets a build through:

```sh
xattr -cr "Binaries/IOS/YourApp.app"
```

**The real fix** is to move the project off a synced folder, because iCloud
re-tags every file the next build creates:

```sh
cp -a ~/Documents/Unreal\ Projects/YourProject ~/projects/YourProject
xattr -cr ~/projects/YourProject
# compare file counts, then delete the original
```

An Unreal project is tens of gigabytes of which `Binaries`, `Intermediate`,
`Saved` and `DerivedDataCache` all regenerate -- syncing it is slow and buys
nothing. Open the `.uproject` from its new path directly: Recent Projects
still points at the old one.

---

## Checking all of it at once

```sh
echo "SDK:"; cd "/Users/Shared/Epic Games/UE_5.8/Engine/Build/BatchFiles" \
  && ./RunUAT.sh Turnkey -command=VerifySdk -platform=IOS \
     -project="$PROJECT" 2>&1 | grep "^IOS:"
echo "Account:"; defaults read com.apple.dt.Xcode IDEProvisioningTeamByIdentifier 2>&1 | grep teamID
echo "Device:";  xcrun devicectl list devices 2>/dev/null | grep -i iphone
echo "Signing:"; grep -A2 XcodeProjectSettings "$PROJECT_DIR/Config/DefaultEngine.ini"
echo "xattrs:";  xattr -r "$PROJECT_DIR/Binaries/IOS" 2>/dev/null | wc -l
```

Four of these report healthy on a machine that cannot build. The fifth,
`xattr`, should read zero.

## Where the logs are

`LocalBuildLogs/Log.txt` is overwritten every run and may belong to a
different project than the one being built -- check its timestamp and which
project it names before reading anything into it.

```sh
~/Library/Logs/Unreal Engine/LocalBuildLogs/Log.txt          # last UAT run
~/Library/Logs/Unreal Engine/<Project>Editor/<project>.log   # editor, kept
<Project>/Saved/Logs/                                        # per-project
~/Library/Logs/Unreal Engine/CrashReportClient/              # crashes
```

A crash log here was the **launcher** rather than the editor, on a
`FUdpSocketReceiver` thread, and had nothing to do with the build. Read the
callstack before assuming which process died.

## The free personal team

A profile from a free account lasts **seven days**. After that the app stops
launching and has to be deployed again. Fine for measurement rigs, not for
anything left on a device.
