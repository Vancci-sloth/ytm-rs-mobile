// The music video's picture in picture (the desktop's mini player with a video): Android
// lets an activity shrink to a corner only when its manifest says it can. MainActivity
// already keeps itself through the size changes that come with it (`configChanges`).
const { AndroidConfig, withAndroidManifest } = require('expo/config-plugins');

module.exports = function withPictureInPicture(config) {
  return withAndroidManifest(config, (c) => {
    const main = AndroidConfig.Manifest.getMainActivityOrThrow(c.modResults);
    main.$['android:supportsPictureInPicture'] = 'true';
    main.$['android:resizeableActivity'] = 'true';
    return c;
  });
};
