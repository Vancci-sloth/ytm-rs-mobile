// A new version of the app to install: when a build is out whose native code isn't this
// one's, a dialog says so a few seconds after the app opens, with the release's notes,
// Later, and Download, which opens the build's page on Expo to install it over this one.
//
// The newest build is announced in `latest.json` on the repository's `android-release`
// branch (`mobile/tools/announce_apk.py` writes it after an EAS build). A build counts as
// another when its runtime, the fingerprint of its native code (expo-updates' runtime
// version), isn't this one's: a change to the JavaScript alone reaches this build as an
// Expo update, with no install. The words are the desktop updater's (What's new, Later,
// Download), so the dialog reads right on a core older than it.
import { useEffect, useState } from 'react';
import { AppState, Linking, Modal, Pressable, ScrollView, Text, View, useWindowDimensions } from 'react-native';
import * as Updates from 'expo-updates';
import { tr, useInsets } from '../core';
import { useTheme } from '../theme';
import { Btn } from './Dialogs';

const LATEST = 'https://raw.githubusercontent.com/Vancci-sloth/ytm-rs-mobile/android-release/latest.json';
/** After the app opens: the song and the page it opens on go first on a slow line. */
const FIRST_LOOK_MS = 5_000;
/** Back from the background after this long, it looks again (a player stays open for days). */
const AGAIN_MS = 6 * 3_600_000;
/** Later: not again for this long, unless the app starts over. */
const LATER_MS = 24 * 3_600_000;

type Release = { url: string; notes: string };

let lastLook = 0;
let snoozedUntil = 0;

/** The release to offer, if the newest build isn't this one; none in a development build,
 * offline or when the file can't be read. */
async function look(): Promise<Release | null> {
  if (!Updates.isEnabled || !Updates.runtimeVersion) return null;
  lastLook = Date.now();
  const abort = new AbortController();
  const timer = setTimeout(() => abort.abort(), 15_000);
  try {
    const res = await fetch(LATEST, { signal: abort.signal });
    if (!res.ok) return null;
    const j = await res.json();
    if (typeof j?.runtime !== 'string' || typeof j?.url !== 'string' || !j.url.startsWith('https://')) return null;
    if (j.runtime === Updates.runtimeVersion) return null;
    return { url: j.url, notes: typeof j.notes === 'string' ? j.notes : '' };
  } catch {
    return null;
  } finally {
    clearTimeout(timer);
  }
}

export function NewVersionLayer() {
  const t = useTheme();
  const insets = useInsets();
  const { width, height } = useWindowDimensions();
  const [release, setRelease] = useState<Release | null>(null);

  useEffect(() => {
    let live = true;
    const check = () => {
      if (Date.now() < snoozedUntil) return;
      look().then((r) => {
        if (live && r) setRelease(r);
      });
    };
    const first = setTimeout(check, FIRST_LOOK_MS);
    const sub = AppState.addEventListener('change', (s) => {
      if (s === 'active' && Date.now() - lastLook > AGAIN_MS) check();
    });
    return () => {
      live = false;
      clearTimeout(first);
      sub.remove();
    };
  }, []);

  if (!release) return null;
  const later = () => {
    snoozedUntil = Date.now() + LATER_MS;
    setRelease(null);
  };
  const download = () => {
    setRelease(null);
    Linking.openURL(release.url).catch(() => {});
  };
  return (
    // As the app's other dialogs: in the middle, a tap outside or Back is Later.
    <Modal transparent visible animationType="fade" onRequestClose={later} statusBarTranslucent navigationBarTranslucent>
      <View style={{ flex: 1, justifyContent: 'center', alignItems: 'center', paddingTop: insets.top, paddingBottom: insets.bottom }}>
        <Pressable accessibilityLabel={tr('settings-later')} style={{ position: 'absolute', inset: 0, backgroundColor: t.shade(0.6) }} onPress={later} />
        <View style={{ width: Math.min(440, width - 64), borderRadius: 28, backgroundColor: t.color.menuSolid, padding: 24, elevation: 16 }}>
          <Text accessibilityRole="header" style={[t.font('bold', 20), { color: t.color.text, lineHeight: 27, marginBottom: 12 }]}>
            {tr('settings-whats-new')}
          </Text>
          {release.notes ? (
            <ScrollView style={{ maxHeight: height * 0.45 }}>
              <Text style={[t.font('regular', 16), { color: t.color.text, lineHeight: 22 }]}>{release.notes}</Text>
            </ScrollView>
          ) : null}
          <View style={{ flexDirection: 'row', columnGap: 8, marginTop: 22 }}>
            <Btn label={tr('settings-later')} kind="soft" grow onPress={later} />
            <Btn label={tr('settings-download')} kind="primary" grow onPress={download} />
          </View>
        </View>
      </View>
    </Modal>
  );
}
