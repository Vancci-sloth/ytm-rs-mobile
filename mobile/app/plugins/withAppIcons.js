// The launcher's icons and the splash on Android, from assets/ (drawn by
// mobile/tools/app-icons.py from the Onii-Sound mark).
//
// Settings › App icon: one activity-alias of MainActivity per colourway (assets/appicons),
// "sumi" on, each an adaptive icon with the themed one (Material You). The app switches
// between them (YtmCoreModule's setAppIcon). MainActivity loses its own launcher entry,
// which the aliases stand in for.
const fs = require('fs');
const path = require('path');
const { AndroidConfig, withAndroidColors, withAndroidManifest, withAndroidStyles, withDangerousMod } = require('expo/config-plugins');

/** The colourways (settings.rs APP_ICONS) and the colour behind each. */
const ICONS = { sumi: '#0A0A0B', washi: '#F4F1EA', shu: '#F0412E' };
const DEFAULT = 'sumi';
const SPLASH = '#0A0A0B';

/** The alias for an icon, as YtmCoreModule names it. */
const alias = (id) => `.AppIcon_${id}`;

function withAliases(config) {
  return withAndroidManifest(config, (c) => {
    const app = AndroidConfig.Manifest.getMainApplicationOrThrow(c.modResults);
    const main = AndroidConfig.Manifest.getMainActivityOrThrow(c.modResults);
    // The launcher's entry is the aliases'.
    main['intent-filter'] = (main['intent-filter'] ?? []).filter((f) => !(f.category ?? []).some((cat) => cat.$['android:name'] === 'android.intent.category.LAUNCHER'));
    app['activity-alias'] = Object.keys(ICONS).map((id) => ({
      $: {
        'android:name': alias(id),
        'android:targetActivity': '.MainActivity',
        'android:enabled': id === DEFAULT ? 'true' : 'false',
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

function withColors(config) {
  return withAndroidColors(config, (c) => {
    for (const [id, color] of Object.entries(ICONS)) {
      c.modResults = AndroidConfig.Colors.assignColorValue(c.modResults, { name: `appicon_${id}_background`, value: color });
    }
    c.modResults = AndroidConfig.Colors.assignColorValue(c.modResults, { name: 'splashscreen_background', value: SPLASH });
    return c;
  });
}

/** The splash: the logo centred on ink (the template stretches the logo over the window),
 * and the same ink behind Android 12's own splash. */
function withSplash(config) {
  return withAndroidStyles(config, (c) => {
    const parent = { name: 'Theme.App.SplashScreen', parent: 'AppTheme' };
    c.modResults = AndroidConfig.Styles.assignStylesValue(c.modResults, { add: true, parent, name: 'android:windowBackground', value: '@drawable/ic_launcher_background' });
    c.modResults = AndroidConfig.Styles.assignStylesValue(c.modResults, { add: true, parent, name: 'android:windowSplashScreenBackground', value: '@color/splashscreen_background' });
    return c;
  });
}

function withIconFiles(config) {
  return withDangerousMod(config, [
    'android',
    (c) => {
      const assets = path.join(c.modRequest.projectRoot, 'assets');
      const res = path.join(c.modRequest.platformProjectRoot, 'app', 'src', 'main', 'res');
      const put = (from, dir, name) => {
        fs.mkdirSync(path.join(res, dir), { recursive: true });
        fs.copyFileSync(path.join(assets, from), path.join(res, dir, name));
      };
      // Icons of a build before these colourways.
      for (const dir of ['mipmap-xxxhdpi', 'mipmap-anydpi-v26']) {
        for (const f of fs.existsSync(path.join(res, dir)) ? fs.readdirSync(path.join(res, dir)) : []) {
          if (f.startsWith('appicon_')) fs.rmSync(path.join(res, dir, f));
        }
      }
      put('appicons/monochrome.png', 'mipmap-xxxhdpi', 'appicon_monochrome.png');
      for (const id of Object.keys(ICONS)) {
        put(`appicons/${id}.png`, 'mipmap-xxxhdpi', `appicon_${id}.png`);
        put(`appicons/${id}-foreground.png`, 'mipmap-xxxhdpi', `appicon_${id}_foreground.png`);
        fs.mkdirSync(path.join(res, 'mipmap-anydpi-v26'), { recursive: true });
        fs.writeFileSync(
          path.join(res, 'mipmap-anydpi-v26', `appicon_${id}.xml`),
          `<?xml version="1.0" encoding="utf-8"?>\n<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n  <background android:drawable="@color/appicon_${id}_background"/>\n  <foreground android:drawable="@mipmap/appicon_${id}_foreground"/>\n  <monochrome android:drawable="@mipmap/appicon_monochrome"/>\n</adaptive-icon>\n`,
        );
      }
      for (const density of ['mdpi', 'hdpi', 'xhdpi', 'xxhdpi', 'xxxhdpi']) {
        put(`splash/${density}.png`, `drawable-${density}`, 'splashscreen_logo.png');
      }
      return c;
    },
  ]);
}

module.exports = (config) => withIconFiles(withSplash(withColors(withAliases(config))));
