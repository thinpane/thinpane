import {useState} from 'react';
import {AppRegistry, PlatformColor, Pressable, Text, View} from 'react-native';
import Bell from 'lucide-react-native/icons/bell';
import House from 'lucide-react-native/icons/house';
import Settings from 'lucide-react-native/icons/settings';
import Svg, {
  Circle,
  Defs,
  Ellipse,
  G,
  Line,
  Path,
  Polygon,
  Polyline,
  Rect,
  SvgUri,
  SvgXml,
} from 'react-native-svg';
import drawings from './svg/drawings';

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
AppRegistry.registerComponent('ViewBoxes', () => ViewBoxes);
AppRegistry.registerComponent('Icons', () => Icons);
AppRegistry.registerComponent('ChangingSvg', () => ChangingSvg);
AppRegistry.registerComponent('WrongShapes', () => WrongShapes);
