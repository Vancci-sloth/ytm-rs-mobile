// The launcher's icons (assets/appicons, drawn by mobile/tools/app-icons.py), by id:
// Settings › App icon's tiles and About's sign-off.
import type { ImageSourcePropType } from 'react-native';

export const APP_ICONS: Record<string, ImageSourcePropType> = {
  sumi: require('../assets/appicons/sumi.png'),
  washi: require('../assets/appicons/washi.png'),
  shu: require('../assets/appicons/shu.png'),
};
