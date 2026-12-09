// Settings › App icon on Android: the desktop's icons (assets/appicons, from
// assets/icon) as the launcher's, one activity-alias of MainActivity each, the classic
// one on. The app switches between them (YtmCoreModule's setAppIcon). MainActivity loses
// its own launcher entry, which the aliases stand in for.
const fs = require('fs');
const path = require('path');
const { AndroidConfig, withAndroidManifest, withDangerousMod } = require('expo/config-plugins');

const ICONS = ['classic', 'official', 'smilering', 'gear', 'wave', 'vinyl', 'lyrics', 'duet', 'kawarp', 'fluent'];

/** The alias for an icon, as YtmCoreModule names it. */
const alias = (id) => `.AppIcon_${id}`;

function withAliases(config) {
  return withAndroidManifest(config, (c) => {
    const app = AndroidConfig.Manifest.getMainApplicationOrThrow(c.modResults);
    const main = AndroidConfig.Manifest.getMainActivityOrThrow(c.modResults);
    // The launcher's entry is the aliases'.
    main['intent-filter'] = (main['intent-filter'] ?? []).filter((f) => !(f.category ?? []).some((cat) => cat.$['android:name'] === 'android.intent.category.LAUNCHER'));
    app['activity-alias'] = ICONS.map((id) => ({
      $: {
        'android:name': alias(id),
        'android:targetActivity': '.MainActivity',
        'android:enabled': id === 'classic' ? 'true' : 'false',
        'android:exported': 'true',
        'android:icon': `@mipmap/appicon_${id}`,
        'android:roundIcon': `@mipmap/appicon_${id}`,
      },
      'intent-filter': [
        {
          action: [{ $: { 'android:name': 'android.intent.action.MAIN' } }],
          category: [{ $: { 'android:name': 'android.intent.category.LAUNCHER' } }],
        },
      ],
    }));
    return c;
  });
}

function withIconFiles(config) {
  return withDangerousMod(config, [
    'android',
    (c) => {
      const res = path.join(c.modRequest.platformProjectRoot, 'app', 'src', 'main', 'res', 'mipmap-xxxhdpi');
      fs.mkdirSync(res, { recursive: true });
      for (const id of ICONS) {
        fs.copyFileSync(path.join(c.modRequest.projectRoot, 'assets', 'appicons', `${id}.png`), path.join(res, `appicon_${id}.png`));
      }
      return c;
    },
  ]);
}

module.exports = (config) => withIconFiles(withAliases(config));
