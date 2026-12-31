import {AppRegistry, Image, Text, View} from 'react-native';

import {SMALL} from './images';
import {styles} from './styles';

// Text with too many lines, cut in each way. The background shows its width.
function CutText() {
  const long = 'The quick brown fox jumps over the lazy dog and runs away';
  const cut = numberOfLines => (
    <View style={styles.texts}>
      {['tail', 'head', 'middle', 'clip'].map(mode => (
        <Text key={mode} numberOfLines={numberOfLines} ellipsizeMode={mode} style={styles.text}>
          {long}
        </Text>
      ))}
      <Text numberOfLines={numberOfLines} style={styles.text}>
        The quick <Text style={styles.large}>brown fox jumps over the lazy</Text> dog
      </Text>
      <Text numberOfLines={numberOfLines} style={styles.text}>
        {'Two\nshort lines'}
      </Text>
    </View>
  );
  return (
    <View style={[styles.window, styles.grid]}>
      {cut(1)}
      {cut(2)}
    </View>
  );
}

// Every kind of line under and through text.
function TextLines() {
  const lines = textDecorationLine => (
    <View style={styles.texts}>
      {['solid', 'double', 'dotted', 'dashed', 'wavy'].map(textDecorationStyle => (
        <Text
          key={textDecorationStyle}
          style={[styles.heading, {textDecorationLine, textDecorationStyle}]}>
          The{' '}
          <Text style={{fontSize: 30, textDecorationColor: '#ff0000'}}>jumpy</Text>
          {' fox'}
        </Text>
      ))}
    </View>
  );
  return (
    <View style={[styles.window, styles.grid]}>
      {lines('underline')}
      {lines('underline line-through')}
    </View>
  );
}

// Images and views that sit in lines of text.
function ViewsInText() {
  const box = <View style={[styles.tiny, styles.blue]} />;
  const image = <Image source={SMALL} style={{width: 30, height: 30}} />;
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={styles.texts}>
        <Text style={styles.text}>
          An image {image} makes its line taller, and {box} fits in one
        </Text>
        <Text style={styles.text}>
          In{' '}
          <Text style={{backgroundColor: '#80ff80', textDecorationLine: 'underline'}}>
            a part {image} with a style
          </Text>
        </Text>
      </View>
      <View style={styles.texts}>
        <Text numberOfLines={1} style={styles.text}>
          {image} Cut text loses {box} what's cut {image}
        </Text>
        <Text style={[styles.text, {textAlign: 'center', width: 180}]}>
          Centered {box}
          {'\n'}
          <View style={[styles.badge, styles.blue]}>
            <Text style={{color: '#ffffff'}}>badge {box} two</Text>
          </View>
        </Text>
      </View>
    </View>
  );
}

// A font that comes with the app, found in both ways, and the system's.
function AppFonts() {
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={styles.texts}>
        <Text style={[styles.heading, {fontFamily: 'Cantarell-Bold'}]}>By its file</Text>
        <Text style={[styles.heading, {fontFamily: 'Cantarell'}]}>By its family</Text>
        <Text style={styles.heading}>The system's</Text>
      </View>
    </View>
  );
}

// Where text goes in its space, and how it fits.
function TextLayouts() {
  const box = {width: 180, height: 60};
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={styles.texts}>
        {['top', 'center', 'bottom'].map(textAlignVertical => (
          <Text key={textAlignVertical} style={[styles.text, box, {textAlignVertical}]}>
            At the {textAlignVertical} <View style={[styles.tiny, styles.blue]} />
          </Text>
        ))}
        <View style={{flexDirection: 'row', alignItems: 'baseline'}}>
          <Text style={[styles.text, styles.large]}>Same</Text>
          <Text style={styles.text}>baseline</Text>
        </View>
      </View>
      <View style={styles.texts}>
        <Text adjustsFontSizeToFit numberOfLines={1} style={[styles.heading, {width: 180}]}>
          Smaller to fit on a line
        </Text>
        <Text adjustsFontSizeToFit style={[styles.heading, box]}>
          Smaller to fit in the height that there is
        </Text>
        <Text style={[styles.text, {width: 180, writingDirection: 'rtl'}]}>To the left!</Text>
        <Text style={[styles.text, {width: 180}]}>Averyveryverylongwordthatdoesntfit</Text>
      </View>
    </View>
  );
}

// The other styles of text, some only on a part.
function TextStyles() {
  const highlight = {backgroundColor: '#80ff80'};
  const shadow = {textShadowColor: '#ff0000', textShadowOffset: {width: 4, height: 4}};
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={styles.texts}>
        <Text style={styles.text}>
          A <Text style={highlight}>part that wraps over two lines</Text> and ends
        </Text>
        <Text style={styles.text}>
          A <Text style={[highlight, styles.large]}>large</Text> part
        </Text>
        <Text style={styles.text}>
          Half{' '}
          <Text style={[highlight, {opacity: 0.5, textDecorationLine: 'underline'}]}>
            see-through
          </Text>
        </Text>
        <Text style={[styles.text, {textTransform: 'uppercase'}]}>
          Upper <Text style={{textTransform: 'lowercase'}}>LOWER</Text>{' '}
          <Text style={{textTransform: 'capitalize'}}>first letters</Text>
        </Text>
      </View>
      <View style={styles.texts}>
        <Text style={[styles.heading, shadow]}>Sharp</Text>
        <Text style={[styles.heading, shadow, {textShadowRadius: 6}]}>Blurred</Text>
        <Text style={[styles.heading, shadow, {textDecorationLine: 'underline'}]}>Underlined</Text>
        <Text style={styles.heading}>1112 0890</Text>
        <Text style={[styles.heading, {fontVariant: ['tabular-nums']}]}>1112 0890</Text>
        <Text style={[styles.heading, {fontVariant: ['oldstyle-nums']}]}>1112 0890</Text>
      </View>
    </View>
  );
}

AppRegistry.registerComponent('AppFonts', () => AppFonts);
AppRegistry.registerComponent('CutText', () => CutText);
AppRegistry.registerComponent('TextLayouts', () => TextLayouts);
AppRegistry.registerComponent('TextLines', () => TextLines);
AppRegistry.registerComponent('ViewsInText', () => ViewsInText);
AppRegistry.registerComponent('TextStyles', () => TextStyles);
