// Leaves out of the APK what the app never uses. Fresco's own decoders for GIF and WebP:
// Android decodes still pictures of both itself, which is all a cover is. And, in release
// builds, the libraries' resources nothing refers to (the bundled pictures are listed as
// kept by `expo export:embed`).
const { withGradleProperties } = require('expo/config-plugins');

const PROPERTIES = {
  'expo.gif.enabled': 'false',
  'expo.webp.enabled': 'false',
  'android.enableShrinkResourcesInReleaseBuilds': 'true',
};

module.exports = function withSmallerApk(config) {
  return withGradleProperties(config, (c) => {
    const others = c.modResults.filter((p) => p.type !== 'property' || !(p.key in PROPERTIES));
    c.modResults = [...others, ...Object.entries(PROPERTIES).map(([key, value]) => ({ type: 'property', key, value }))];
    return c;
  });
};
