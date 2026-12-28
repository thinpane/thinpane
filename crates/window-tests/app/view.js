import {useEffect, useState} from 'react';
import {
  Animated,
  AppRegistry,
  FlatList,
  Image,
  ImageBackground,
  Text,
  useAnimatedValue,
  View,
} from 'react-native';

import {Expect, LARGE, MeasuredImage, SMALL, WatchedImage} from './images';
import {RAINBOW, styles} from './styles';

// Two pairs of overlapping boxes. The red one is first in both, but in the pair
// on the right it's raised.
function Stacking() {
  const pair = zIndex => (
    <View style={styles.pair}>
      <View style={[styles.box, styles.red, {zIndex}]} />
      <View style={[styles.box, styles.blue]} />
    </View>
  );
  return (
    <View style={styles.window}>
      {pair(undefined)}
      {pair(1)}
    </View>
  );
}

// Each is 80 by 80, and 20 from the others.
function Borders() {
  const colors = {
    borderTopColor: '#ff0000',
    borderRightColor: '#00ff00',
    borderBottomColor: '#0000ff',
    borderLeftColor: '#000000',
  };
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={[styles.cell, {borderWidth: 10, borderColor: '#0000ff'}]} />
      <View style={[styles.cell, {borderWidth: 10, ...colors}]} />
      <View style={[styles.cell, {borderWidth: 10, borderRadius: 40, ...colors}]} />
      <View style={[styles.cell, {borderBottomWidth: 10, borderRightWidth: 20}]} />
      <View style={[styles.cell, {borderWidth: 10, borderRadius: 30, borderLeftWidth: 0}]} />
      <View style={[styles.cell, {borderWidth: 5, borderStyle: 'dashed'}]} />
      <View style={[styles.cell, {borderWidth: 5, borderStyle: 'dotted', borderRadius: 20}]} />
      <View style={[styles.cell, {borderBottomWidth: 5, borderStyle: 'dotted'}]} />
      <View style={[styles.cell, {borderWidth: 8, borderColor: '#0000ff80'}]} />
      <View style={[styles.cell, {borderWidth: 6, borderStyle: 'dotted', ...colors}]} />
      <View style={[styles.cell, {borderWidth: 10, borderColor: 'transparent'}]} />
      <View style={styles.triangle} />
      <View
        style={[styles.cell, {borderWidth: 6, borderRadius: 30, borderStyle: 'dashed', ...colors}]}
      />
      <View
        style={[
          styles.cell,
          {borderWidth: 4, borderBottomWidth: 12, borderRadius: 30, borderStyle: 'dotted'},
        ]}
      />
      <View
        style={[
          styles.cell,
          {borderWidth: 6, borderLeftWidth: 0, borderRadius: 30, borderStyle: 'dashed', ...colors},
        ]}
      />
    </View>
  );
}

function Outlines() {
  const outline = {outlineColor: '#0000ff'};
  return (
    <View style={[styles.window, styles.grid]}>
      <View style={[styles.cell, outline, {outlineWidth: 5, outlineOffset: 4}]} />
      <View
        style={[styles.cell, outline, {borderRadius: 20, outlineWidth: 3, outlineStyle: 'dashed'}]}
      />
    </View>
  );
}

// A box that reaches out of its parent on all sides but the left.
function Clipping() {
  const cell = (style, child) => (
    <View style={[styles.cell, style]}>
      <View style={[styles.overflowing, child]} />
    </View>
  );
  const clips = {overflow: 'hidden'};
  return (
    <View style={[styles.window, styles.grid]}>
      {cell()}
      {cell(clips)}
      {cell([clips, {borderRadius: 40}])}
      {cell([clips, {borderRadius: 30, borderWidth: 10, borderLeftWidth: 20}])}
      {cell([clips, {borderRadius: 30, opacity: 0.5, outlineWidth: 4}])}
      {cell([clips, {borderRadius: 40}], {
        overflow: 'hidden',
        borderRadius: 20,
        borderWidth: 5,
        borderColor: '#0000ff',
      })}
    </View>
  );
}

// Lists of colors: with a header, a footer and separators, the same upside down,
// horizontal, in columns, and empty.
function Lists() {
  const box = (width, height, backgroundColor) => <View style={{width, height, backgroundColor}} />;
  const around = {
    ListHeaderComponent: box(100, 20, '#000000'),
    ListFooterComponent: box(100, 10, '#808080'),
  };
  const list = props => (
    <FlatList
      data={RAINBOW}
      keyExtractor={color => color}
      renderItem={({item}) => box(100, 20, item)}
      style={styles.list}
      {...props}
    />
  );
  return (
    <View style={[styles.window, styles.grid]}>
      {list({...around, ItemSeparatorComponent: () => box(100, 5, '#ffffff')})}
      {list({...around, inverted: true})}
      {list({horizontal: true, renderItem: ({item}) => box(20, 60, item)})}
      {list({horizontal: true, inverted: true, renderItem: ({item}) => box(20, 60, item)})}
      {list({numColumns: 3, renderItem: ({item}) => box(30, 30, item)})}
      {list({...around, data: [], ListEmptyComponent: box(50, 50, '#ff0000')})}
    </View>
  );
}

// Changes color after a few frames, in which nothing else changes.
function Waiting() {
  const [done, setDone] = useState(false);
  useEffect(() => {
    let frames = 0;
    const wait = () => (++frames < 10 ? requestAnimationFrame(wait) : setDone(true));
    requestAnimationFrame(wait);
  }, []);
  return <View style={[styles.window, {backgroundColor: done ? '#00ff00' : '#ff0000'}]} />;
}

// The same view with a child that sticks out, changed in different ways.
function Filters() {
  const shadow = {dropShadow: {offsetX: 8, offsetY: 8, standardDeviation: 3, color: '#0000ff'}};
  const cell = (filter, style) => (
    <View style={[styles.filtered, {filter}, style]}>
      <View style={[styles.corner, {top: 40, left: 50, borderRadius: 15}]} />
    </View>
  );
  return (
    <View style={[styles.window, styles.grid, {gap: 40, padding: 30}]}>
      {cell([])}
      {cell([{blur: 4}])}
      {cell([{brightness: 0.5}])}
      {cell([{contrast: 2}])}
      {cell([{grayscale: 1}])}
      {cell([{hueRotate: '90deg'}])}
      {cell([{invert: 1}])}
      {cell([{opacity: 0.5}])}
      {cell([{saturate: 0.3}])}
      {cell([{sepia: 1}])}
      {cell([shadow])}
      {cell([shadow, {grayscale: 1}])}
      {cell([{grayscale: 1}, shadow])}
      {cell([shadow], {opacity: 0.5})}
      {cell('blur(2px) invert(100%)')}
      {cell([shadow], {transform: [{rotate: '45deg'}]})}
      <View style={{width: 70, height: 60, overflow: 'hidden', borderRadius: 20}}>
        {cell([shadow])}
      </View>
    </View>
  );
}

// Each changes the stripes behind it: blurred without anything else to draw, tinted, turned and
// with a child that reaches out of it, with a border and blurred itself, faded, inverted, in a
// view that cuts it off, and across the edges of the window.
function BackdropFilters() {
  const cell = (backdropFilter, style, child) => (
    <View
      style={[styles.cell, {backgroundColor: undefined, borderRadius: 20, backdropFilter}, style]}
    >
      {child}
    </View>
  );
  const stripes = {
    backgroundImage: 'linear-gradient(to right, #ff0000 50%, #0000ff 50%)',
    backgroundSize: '30px 100%',
  };
  const child = <View style={[styles.corner, {top: 60, left: 60, backgroundColor: '#00ff00'}]} />;
  return (
    <View style={[styles.window, styles.grid, stripes]}>
      {cell('blur(8px)')}
      {cell([{blur: 8}], {backgroundColor: '#ffffff80'})}
      {cell('blur(8px)', {transform: [{rotate: '30deg'}]}, child)}
      {cell('blur(8px)', {borderWidth: 5, borderColor: '#ffff00', filter: 'blur(2px)'}, child)}
      {cell('blur(8px)', {backgroundColor: '#ffffff80', opacity: 0.5}, child)}
      {cell('invert(1)')}
      <View style={[styles.cell, {backgroundColor: undefined, overflow: 'hidden'}]}>
        {cell('blur(8px)', {left: 20, top: 20})}
      </View>
      {cell('blur(8px)', {position: 'absolute', right: -20, bottom: -20, width: 200})}
    </View>
  );
}

// Each view turns around its middle, and has a red box in its top left corner.
function Transforms() {
  const cell = (style, child) => (
    <View style={[styles.cell, style]}>
      <View style={[styles.corner, child]} />
    </View>
  );
  const flipped = {transform: [{rotateY: '180deg'}]};
  return (
    <View style={[styles.window, styles.grid, {gap: 40, padding: 40}]}>
      {cell({transform: [{translateX: 10}, {translateY: '-25%'}]})}
      {cell({transform: [{scale: 1.25}, {scaleX: -1}]})}
      {cell({transform: [{rotate: '30deg'}], borderWidth: 5, borderRadius: 20})}
      {cell({transform: [{skewX: '20deg'}]})}
      {cell({transform: [{rotate: '45deg'}], transformOrigin: 'top left'})}
      {cell({transform: [{rotate: '30deg'}], overflow: 'hidden'}, {left: -10, top: -10})}
      {cell({transform: [{rotate: '30deg'}], opacity: 0.5}, {transform: [{rotate: '-30deg'}]})}
      {cell(flipped)}
      {cell({backfaceVisibility: 'hidden', transform: [{scaleX: -1}]})}
      {cell([flipped, {backfaceVisibility: 'hidden'}])}
    </View>
  );
}

function Shadows() {
  const cell = (boxShadow, style) => <View style={[styles.cell, {boxShadow}, style]} />;
  return (
    <View style={[styles.window, styles.grid, {gap: 40, padding: 40}]}>
      {cell('10px 10px #0000ff')}
      {cell('0 5px 20px black')}
      {cell('0 0 0 10px #0000ff', {borderRadius: 20})}
      {cell('0 0 15px 5px #0000ff', {borderRadius: 40})}
      {cell('inset 10px 10px #0000ff', {borderWidth: 5, borderRadius: 20})}
      {cell('inset 0 0 20px black')}
      {cell('-8px -8px #ff0000, 8px 8px #0000ff, 0 0 0 12px #00ff00')}
      {cell('15px 15px 10px black', {backgroundColor: '#ffff0080'})}
      {cell('0 0 10px black', {transform: [{rotate: '30deg'}]})}
      {cell('10px 10px #0000ff', {opacity: 0.5})}
    </View>
  );
}

// The `shadow*` styles. The first row has solid backgrounds, and shadows the shape of
// the box. The second has a transparent one, text, an image and a view with another in
// it, which shadows follow. The last has none.
function OldShadows() {
  const shadow = {
    shadowColor: '#0000ff',
    shadowOffset: {width: 8, height: 8},
    shadowOpacity: 1,
    shadowRadius: 0,
  };
  const soft = {shadowOffset: {width: 0, height: 4}, shadowOpacity: 0.5, shadowRadius: 8};
  const cell = (style, children) => <View style={[styles.cell, style]}>{children}</View>;
  const empty = {backgroundColor: undefined};
  return (
    <View style={[styles.window, styles.grid, {gap: 40, padding: 40}]}>
      {cell(shadow)}
      {cell({...soft, borderRadius: 20})}
      {cell({...shadow, shadowColor: '#0000ff80', shadowOpacity: 0.5})}
      {cell({...shadow, boxShadow: '-8px -8px #ff0000'})}
      {cell({shadowOpacity: 1})}
      {cell({...shadow, backgroundColor: '#ffff0080'})}
      {cell([shadow, empty], <Text style={{fontSize: 30}}>Text</Text>)}
      <Image source={FADED} style={[{width: 80, height: 80}, shadow]} />
      {cell(
        [soft, empty],
        <View style={{width: 40, height: 40, borderRadius: 20, backgroundColor: '#ff0000'}} />,
      )}
      {cell({...shadow, shadowOpacity: 0})}
    </View>
  );
}

function Gradients() {
  const cell = (backgroundImage, style) => (
    <View style={[styles.cell, {width: 100, backgroundImage}, style]} />
  );
  const dot = 'radial-gradient(circle, red 5px, transparent 6px)';
  return (
    <View style={[styles.window, styles.grid]}>
      {cell('linear-gradient(red, blue)')}
      {cell('linear-gradient(45deg, red, blue)')}
      {cell('linear-gradient(to top left, red 50%, blue 50%)')}
      {cell('linear-gradient(to right, red, yellow 20px, lime, blue 90%)')}
      {cell('linear-gradient(to right, red -50%, 0%, blue 150%)')}
      {cell('linear-gradient(to right, #ff0000, transparent)', {borderRadius: 40})}
      {cell('radial-gradient(red, blue)')}
      {cell('radial-gradient(circle closest-side, red 50%, blue)')}
      {cell('radial-gradient(circle at 20px 20px, red -20px, blue 60px)')}
      {cell('radial-gradient(closest-side at top left, red, blue)')}
      {cell('radial-gradient(40px 20px at right 30px bottom 20px, red, blue)')}
      {cell(`${dot}, linear-gradient(white, blue)`, {backgroundSize: '20px 20px, auto'})}
      {cell(dot, {backgroundSize: '30px 30px', backgroundRepeat: 'space'})}
      {cell(dot, {backgroundSize: '30px 30px', backgroundRepeat: 'round'})}
      {cell(dot, {backgroundSize: '30px 30px', backgroundRepeat: 'repeat-x'})}
      {cell(dot, {
        backgroundSize: '30px 30px',
        backgroundRepeat: 'no-repeat',
        backgroundPosition: 'right 10px bottom',
      })}
      {cell('linear-gradient(to right, red, blue)', {borderWidth: 10, borderColor: '#00000040'})}
    </View>
  );
}

// Each has a box with half of a gradient over it, in a different mode.
function Blending() {
  const modes = [
    'normal', 'multiply', 'screen', 'overlay', 'darken', 'lighten', 'color-dodge', 'color-burn',
    'hard-light', 'soft-light', 'difference', 'exclusion', 'hue', 'saturation', 'color',
    'luminosity', 'plus-lighter',
  ];
  const cell = (mixBlendMode, style) => (
    <View key={mixBlendMode} style={[styles.cell, {backgroundColor: '#a06030'}, style]}>
      <View style={[styles.blended, {mixBlendMode}]} />
    </View>
  );
  return (
    <View style={[styles.window, styles.grid]}>
      {modes.map(mode => cell(mode))}
      <View style={[styles.cell, {backgroundColor: '#a06030'}]}>
        <View style={{isolation: 'isolate'}}>
          <View style={[styles.blended, {mixBlendMode: 'multiply'}]} />
        </View>
      </View>
    </View>
  );
}

const FADED = require('./images/faded.png');

// Two by two pixels.
const TINY = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGN4YGBgsMCAwSDgwYcDCgAjXgVxCAUAPgAAAABJRU5ErkJggg==';

// The first two rows show each way to resize an image that's smaller than its view
// and one that's larger. In the last, the first has a border and padding, and the
// last is missing.
function Images() {
  const modes = ['cover', 'contain', 'stretch', 'center', 'repeat', 'none'];
  return (
    <View style={[styles.window, styles.grid]}>
      {[SMALL, LARGE].map(source =>
        modes.map(mode => (
          <Image key={`${source} ${mode}`} source={source} resizeMode={mode} style={styles.image} />
        )),
      )}
      <Image source={LARGE} style={[styles.image, styles.framed]} />
      <Image source={LARGE} style={[styles.image, {borderRadius: 40, opacity: 0.5}]} />
      <Image source={FADED} style={styles.image} />
      <Image source={{uri: TINY}} style={styles.image} />
      <Image source={SMALL} style={[styles.image, {transform: [{rotate: '30deg'}]}]} />
      <Image source={{uri: 'file:///missing.png'}} style={styles.image} />
    </View>
  );
}

// Tinted, tinted with a transparent color, tinted by an animation that ends with
// blue, and tinted and blurred. Then blurred, blurred and larger than its file, the
// default of a missing one, and one behind a yellow box.
function ImageEffects() {
  const progress = useAnimatedValue(0);
  useEffect(() => {
    Animated.timing(progress, {toValue: 1, duration: 100, useNativeDriver: true}).start();
  }, [progress]);
  const tintColor = progress.interpolate({
    inputRange: [0, 1],
    outputRange: ['#ff0000', '#0000ff'],
  });
  return (
    <View style={[styles.window, styles.grid]}>
      <Image source={FADED} tintColor="#1f6feb" style={styles.image} />
      <Image source={FADED} style={[styles.image, {tintColor: '#ff000080'}]} />
      <Animated.Image source={LARGE} style={[styles.image, {tintColor}]} />
      <Image source={FADED} tintColor="#1f6feb" blurRadius={4} style={styles.image} />
      <Image source={LARGE} blurRadius={4} style={styles.image} />
      <Image source={{uri: TINY}} blurRadius={8} style={styles.image} />
      <Image
        source={{uri: 'file:///missing.png'}}
        defaultSource={SMALL}
        resizeMode="contain"
        style={styles.image}
      />
      <ImageBackground source={LARGE} style={styles.image} imageStyle={{borderRadius: 20}}>
        <View style={[styles.tiny, {backgroundColor: '#ffff00'}]} />
      </ImageBackground>
    </View>
  );
}

function ImageEvents() {
  const loaded = ['onLoadStart', 'onLoad 400x300', 'onLoadEnd'];
  const failed = ['onLoadStart', 'onError reason', 'onLoadEnd'];
  const broken = 'data:image/png;base64,aGk=';
  const {uri} = Image.resolveAssetSource(LARGE);
  return (
    <View style={styles.window}>
      <Expect events={loaded}>
        {report => <WatchedImage report={report} source={LARGE} />}
      </Expect>
      <Expect events={failed}>
        {report => <WatchedImage report={report} source={{uri: broken}} />}
      </Expect>
      <Expect events={['400x300']}>{report => <MeasuredImage report={report} uri={uri} />}</Expect>
      <Expect events={['missing']}>
        {report => <MeasuredImage report={report} uri="file:///missing.png" />}
      </Expect>
      <Expect events={['taken away']}>{report => <ShortImage report={report} />}</Expect>
    </View>
  );
}

// Goes as soon as it starts to load.
function ShortImage({report}) {
  const [isShown, setIsShown] = useState(true);
  const onLoadStart = () => {
    setIsShown(false);
    report('taken away');
  };
  // It's the only one of this size, so it isn't there already.
  return (
    isShown && <Image source={LARGE} style={styles.short} onLoadStart={onLoadStart} />
  );
}

AppRegistry.registerComponent('Borders', () => Borders);
AppRegistry.registerComponent('Clipping', () => Clipping);
AppRegistry.registerComponent('Outlines', () => Outlines);
AppRegistry.registerComponent('Shadows', () => Shadows);
AppRegistry.registerComponent('OldShadows', () => OldShadows);
AppRegistry.registerComponent('Gradients', () => Gradients);
AppRegistry.registerComponent('Filters', () => Filters);
AppRegistry.registerComponent('BackdropFilters', () => BackdropFilters);
AppRegistry.registerComponent('Blending', () => Blending);
AppRegistry.registerComponent('Stacking', () => Stacking);
AppRegistry.registerComponent('Images', () => Images);
AppRegistry.registerComponent('ImageEffects', () => ImageEffects);
AppRegistry.registerComponent('ImageEvents', () => ImageEvents);
AppRegistry.registerComponent('Lists', () => Lists);
AppRegistry.registerComponent('Waiting', () => Waiting);
AppRegistry.registerComponent('Transforms', () => Transforms);
