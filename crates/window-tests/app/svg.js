import {useLayoutEffect, useRef, useState} from 'react';
import {AppRegistry, PlatformColor, Pressable, Text, View} from 'react-native';
import Bell from 'lucide-react-native/icons/bell';
import House from 'lucide-react-native/icons/house';
import Settings from 'lucide-react-native/icons/settings';
import Svg, {
  Circle,
  ClipPath,
  Defs,
  Ellipse,
  G,
  Image,
  Line,
  Path,
  Polygon,
  Polyline,
  Rect,
  SvgUri,
  SvgXml,
  Text as SvgText,
  TSpan,
  Use,
} from 'react-native-svg';
import {LARGE, SMALL} from './images';
import drawings from './svg/drawings';
import texts from './svg/texts';

const STAR = '50,5 79,95 3,39 97,39 21,95';

// Each in a square of 100.
const SHAPES = [
  <Rect x={10} y={20} width="80%" height={60} fill="#1c71d8" />,
  <Rect x={10} y={20} width={80} height={60} rx={30} ry={15} fill="none" stroke="#1c71d8" strokeWidth={5} />,
  <Circle cx="50%" cy="50%" r={40} fill="#e01b24" fillOpacity={0.5} stroke="#e01b24" strokeWidth="4%" />,
  <Ellipse cx={50} cy={50} rx={45} ry={25} stroke="#2ec27e" strokeWidth={3} strokeDasharray="12 6 3" />,
  <Polygon points={STAR} fill="#f5c211" />,
  <Polygon points={STAR} fill="#f5c211" fillRule="evenodd" stroke="#000000" strokeLinejoin="round" strokeWidth={3} />,
  <Polyline points="10,80 30,20 50,80 70,20 90,80" fill="none" stroke="#813d9c" strokeLinejoin="bevel" strokeWidth={8} />,
  <Path d="M10 50a40 25 30 1 1 80 0t-20 20s-20 20-30 0q-10-40-30 0z" fill="#99c1f1" stroke="#1a5fb4" />,
  // Its own, or those of the group around it.
  <G fill="#26a269" stroke="#000000" strokeWidth={4}>
    <Circle cx={30} cy={30} r={20} />
    <Circle cx={70} cy={30} r={20} fill="#ffffff" />
    <G stroke="none">
      <Circle cx={30} cy={70} r={20} />
      <Circle cx={70} cy={70} r={20} stroke="#e01b24" strokeOpacity={0.5} />
    </G>
  </G>,
  // Fades as one, so it doesn't show where they overlap.
  <G opacity={0.5}>
    <Circle cx={40} cy={50} r={30} fill="#e01b24" />
    <Circle cx={60} cy={50} r={30} fill="#1c71d8" />
  </G>,
  <G stroke="#000000" strokeWidth={10}>
    <Line x1={20} y1={20} x2={80} y2={20} />
    <Line x1={20} y1={50} x2={80} y2={50} strokeLinecap="round" />
    <Line x1={20} y1={80} x2={80} y2={80} strokeLinecap="square" />
  </G>,
  <G transform="translate(50 50) rotate(45) scale(4 1)">
    <Rect x={-10} y={-10} width={20} height={20} fill="none" stroke="#e66100" strokeWidth={2} />
    <Rect x={-5} y={-5} width={10} height={10} fill="none" stroke="#e66100" strokeWidth={2} vectorEffect="non-scaling-stroke" />
  </G>,
  // Only what's in the inner one is cut off at its edges.
  <>
    <Svg x={0} y={0} width={50} height={50} viewBox="0 0 10 10">
      <Circle cx={8} cy={8} r={5} fill="#1c71d8" />
    </Svg>
    <Circle cx={75} cy={75} r={20} fill="#1c71d8" />
  </>,
  <>
    <Defs>
      <Circle cx={50} cy={50} r={50} fill="#e01b24" />
    </Defs>
    <Rect width={100} height={100} display="none" fill="#e01b24" />
    <Path d="M40 40h20v20h-20z" />
  </>,
];

function Shapes() {
  return (
    <View style={{flex: 1, flexDirection: 'row', flexWrap: 'wrap', backgroundColor: '#ffffff'}}>
      {SHAPES.map((shape, index) => (
        <Svg key={index} width={100} height={100}>
          {shape}
        </Svg>
      ))}
    </View>
  );
}

function Drawings() {
  return (
    <View style={{flex: 1, flexDirection: 'row', flexWrap: 'wrap', backgroundColor: '#ffffff'}}>
      {drawings.map((drawing, index) => (
        <SvgXml key={index} xml={`<svg width="100" height="100">${drawing}</svg>`} />
      ))}
    </View>
  );
}

function SvgTexts() {
  return (
    <View style={{flex: 1, flexDirection: 'row', flexWrap: 'wrap', backgroundColor: '#ffffff'}}>
      {texts.map((text, index) => (
        <SvgXml
          key={index}
          xml={`<svg width="100" height="100"><g font-family="Cantarell-Bold">${text}</g></svg>`}
        />
      ))}
    </View>
  );
}

// The first has no size of its own, and the last tells when it's there.
function SvgImages() {
  const [size, setSize] = useState();
  const image = {y: 10, width: 80, height: 80, href: LARGE};
  return (
    <Svg style={{backgroundColor: '#ffffff'}}>
      <Defs>
        <ClipPath id="round">
          <Circle cx={50} cy={50} r={40} />
        </ClipPath>
      </Defs>
      <Image x={10} y={10} href={SMALL} />
      <Image x={110} {...image} />
      <Image x={210} {...image} preserveAspectRatio="xMidYMid slice" />
      <Image x={310} {...image} preserveAspectRatio="none" opacity={0.5} />
      <G x={400} clipPath="url(#round)">
        <Image
          x={10}
          {...image}
          preserveAspectRatio="xMinYMin slice"
          onLoad={({nativeEvent: {source}}) => setSize(source)}
        />
      </G>
      {size && <Rect width={size.width / 100} height={5} fill="#0000ff" />}
    </Svg>
  );
}

// Shows a color for what was pressed last, at the bottom.
function PressedShapes() {
  const [color, setColor] = useState('#ffffff');
  const press = shade => ({onPress: () => setColor(shade)});
  return (
    <View style={{flex: 1, backgroundColor: '#ffffff'}}>
      <Svg height={50} {...press('#000000')}>
        <Defs>
          <ClipPath id="left">
            <Rect width={25} height={50} />
          </ClipPath>
          <G id="square">
            <Rect x={210} y={10} width={30} height={30} />
          </G>
        </Defs>
        <Circle cx={25} cy={25} r={25} {...press('#ff0000')} />
        <G {...press('#00ff00')} transform="translate(50 0) scale(5)">
          <Path d="M0 5h10" stroke="#000000" strokeWidth={4} />
          <Rect x={2} y={4} width={2} height={2} pointerEvents="none" fill="#ffffff" />
        </G>
        <G clipPath="url(#left)" transform="translate(100 0)">
          <Rect width={50} height={50} {...press('#0000ff')} />
        </G>
        <SvgText x={150} y={45} fontSize={50} fontFamily="Cantarell-Bold" {...press('#ffff00')}>
          <TSpan>o</TSpan>
          <TSpan onPress={() => setColor('#00ffff')}>o</TSpan>
        </SvgText>
        <Use href="#square" {...press('#ff00ff')} />
      </Svg>
      <View style={{flex: 1, backgroundColor: color}} />
    </View>
  );
}

const rounded = value =>
  JSON.stringify(value, (_, part) => (typeof part === 'number' ? Math.round(part * 100) / 100 : part));

// Blue if everything measures what it should as soon as it's rendered.
function MeasuredShapes() {
  const path = useRef();
  const group = useRef();
  const text = useRef();
  const gone = useRef();
  const dot = useRef();
  const [isRight, setRight] = useState(false);
  useLayoutEffect(() => {
    const measured = {
      box: path.current.getBBox({stroke: false}),
      stroked: path.current.getBBox(),
      length: path.current.getTotalLength(),
      middle: path.current.getPointAtLength(15),
      fill: [path.current.isPointInFill({x: 7, y: 2}), path.current.isPointInFill({x: 2, y: 7})],
      stroke: [path.current.isPointInStroke({x: 5, y: 0}), path.current.isPointInStroke({x: 5, y: 5})],
      matrix: path.current.getCTM(),
      group: group.current.getBBox({stroke: false}),
      clipped: gone.current.getBBox(),
      dot: dot.current.getBBox(),
    };
    const expected = {
      box: {x: 0, y: 0, width: 10, height: 10},
      stroked: {x: -1, y: -1, width: 12, height: 12},
      length: 20,
      middle: {x: 10, y: 5},
      fill: [true, false],
      stroke: [true, false],
      matrix: {a: 4, b: 0, c: 0, d: 4, e: 24, f: 4},
      group: {x: 2, y: 2, width: 20, height: 20},
      clipped: {x: 0, y: 0, width: 0, height: 0},
      dot: {x: 5, y: 5, width: 0, height: 0},
    };
    const {width, height} = text.current.getBBox();
    const isText = width > 40 && width < 80 && height > 20 && height < 40;
    if (rounded(measured) === rounded(expected) && isText) {
      setRight(true);
    } else {
      console.warn(rounded(measured), width, height);
    }
  }, []);
  return (
    <View style={{flex: 1, backgroundColor: isRight ? '#0000ff' : '#ffffff'}}>
      <Svg width={100} height={60} viewBox="0 0 50 30">
        <Defs>
          <ClipPath id="nothing">
            <Rect x={50} width={10} height={10} />
          </ClipPath>
        </Defs>
        <G ref={group} transform="translate(10 0)">
          <G transform="translate(2 2) scale(2)">
            <Path ref={path} d="M0 0h10v10" stroke="#000000" strokeWidth={2} strokeLinecap="square" />
          </G>
        </G>
        <Rect ref={gone} width={10} height={10} clipPath="url(#nothing)" />
        <Path ref={dot} d="M5 5L5 5" stroke="#000000" />
        <SvgText ref={text} fontSize={20} fontFamily="Cantarell-Bold">
          Hello
        </SvgText>
      </Svg>
    </View>
  );
}

// How a square fits into others, in their own colors.
function ViewBoxes() {
  const square = (
    <>
      <Rect x={10} y={10} width={20} height={20} fill="#ffffff" stroke="currentColor" strokeWidth={2} />
      <Path d="M10 10l20 20" stroke="currentColor" strokeWidth={2} />
    </>
  );
  const props = {viewBox: '10 10 20 20', style: {backgroundColor: '#deddda', margin: 5}};
  return (
    <View style={{flex: 1, flexDirection: 'row', flexWrap: 'wrap', backgroundColor: '#ffffff'}}>
      <Svg width={90} height={40} color="#e01b24" {...props}>{square}</Svg>
      <Svg width={90} height={40} preserveAspectRatio="xMinYMin meet" {...props}>{square}</Svg>
      <Svg width={90} height={40} preserveAspectRatio="xMaxYMax slice" {...props}>{square}</Svg>
      <Svg width={90} height={40} preserveAspectRatio="none" {...props}>{square}</Svg>
      <Svg width={40} height={40} color={PlatformColor('AccentColor')} {...props}>{square}</Svg>
      <View style={{width: 40, height: 40, margin: 5}}>
        <Svg viewBox="10 10 20 20" opacity={0.3}>{square}</Svg>
      </View>
    </View>
  );
}

// From other packages and files.
const XML = `<?xml version="1.0"?>
  <svg viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg">
    <style>.unused { fill: red }</style>
    <g style="fill: #1c71d8; stroke: currentColor"><path d="M4 4h16v16h-16z"/></g>
  </svg>`;

function Icons() {
  return (
    <View
      style={{
        flex: 1,
        flexDirection: 'row',
        alignItems: 'center',
        gap: 8,
        padding: 8,
        backgroundColor: '#ffffff',
      }}>
      <House />
      <Bell color="#e01b24" size={48} />
      <Settings color="#1c71d8" size={48} strokeWidth={1} />
      <Bell color="#2ec27e" size={32} fill="#8ff0a4" absoluteStrokeWidth />
      <SvgXml xml={XML} width={32} height={32} color="#000000" />
      <SvgUri uri={`data:image/svg+xml;base64,${btoa(XML)}`} width={32} height={32} color="#e01b24" />
    </View>
  );
}

// A window full of a color, which changes with each click.
function ChangingSvg() {
  const [count, setCount] = useState(0);
  return (
    <Pressable onPress={() => setCount(count + 1)} style={{flex: 1, backgroundColor: '#ffffff'}}>
      <Svg viewBox="0 0 10 10" preserveAspectRatio="none">
        {count < 3 && (
          <Rect
            width={count < 2 ? 10 : 5}
            height={10}
            fill={count === 0 ? '#ff0000' : '#0000ff'}
          />
        )}
      </Svg>
    </Pressable>
  );
}

// Says what's wrong with one of its shapes, and shows the other.
function WrongShapes() {
  return (
    <Svg style={{backgroundColor: '#ffffff'}}>
      <Path d="M0 0h50v50z L" fill="#ff0000" />
      <Rect width={50} height={50} fill="#0000ff" />
      <Text>Not a shape</Text>
    </Svg>
  );
}

AppRegistry.registerComponent('Shapes', () => Shapes);
AppRegistry.registerComponent('Drawings', () => Drawings);
AppRegistry.registerComponent('SvgTexts', () => SvgTexts);
AppRegistry.registerComponent('SvgImages', () => SvgImages);
AppRegistry.registerComponent('PressedShapes', () => PressedShapes);
AppRegistry.registerComponent('MeasuredShapes', () => MeasuredShapes);
AppRegistry.registerComponent('ViewBoxes', () => ViewBoxes);
AppRegistry.registerComponent('Icons', () => Icons);
AppRegistry.registerComponent('ChangingSvg', () => ChangingSvg);
AppRegistry.registerComponent('WrongShapes', () => WrongShapes);
