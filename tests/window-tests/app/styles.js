import {StyleSheet} from 'react-native';

export const RAINBOW = ['#ff0000', '#ffaa00', '#ffff00', '#00ff00', '#00aaff', '#0000ff', '#aa00ff'];

export const styles = StyleSheet.create({
  backdrop: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    backgroundColor: '#00000080',
  },
  window: {flex: 1, flexDirection: 'row', backgroundColor: '#ffffff'},
  grid: {flexWrap: 'wrap', alignContent: 'flex-start', gap: 20, padding: 20},
  texts: {width: 180, alignItems: 'flex-start', gap: 8},
  text: {fontSize: 16, color: '#000000', backgroundColor: '#ffff00'},
  // Text cuts what reaches out of its lines, unless it's told not to.
  heading: {fontSize: 22, color: '#000000', overflow: 'visible'},
  large: {fontSize: 22, color: '#ff0000'},
  cell: {width: 80, height: 80, backgroundColor: '#ffff00'},
  square: {width: 50, height: 50},
  badge: {paddingHorizontal: 8, borderRadius: 10},
  tiny: {width: 10, height: 10},
  short: {width: 30, height: 5},
  image: {width: 80, height: 80, backgroundColor: '#dddddd'},
  framed: {borderWidth: 6, borderColor: '#404040', borderRadius: 20, padding: 4},
  // A trick that only works if transparent borders are.
  triangle: {
    borderLeftWidth: 40,
    borderRightWidth: 40,
    borderBottomWidth: 80,
    borderColor: 'transparent',
    borderBottomColor: '#0000ff',
  },
  scrollView: {width: 200, height: 200, flexGrow: 0, backgroundColor: '#dddddd'},
  list: {width: 100, height: 200, flexGrow: 0, backgroundColor: '#dddddd'},
  rows: {width: 100, flexGrow: 0},
  blended: {
    width: 60,
    height: 60,
    left: 30,
    backgroundImage: 'linear-gradient(to right, #204080, white)',
  },
  filtered: {
    width: 70,
    height: 60,
    backgroundImage: 'linear-gradient(to right, #40a060, #ffff00)',
  },
  corner: {width: 30, height: 30, backgroundColor: '#ff0000'},
  overflowing: {top: 20, left: 20, width: 80, height: 80, backgroundColor: '#ff0000'},
  pair: {width: 200, height: 200},
  box: {position: 'absolute', width: 100, height: 100},
  red: {left: 20, top: 20, backgroundColor: '#ff0000'},
  blue: {left: 60, top: 60, backgroundColor: '#0000ff'},
});
