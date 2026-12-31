import {useEffect, useRef, useState} from 'react';
import {Image, View} from 'react-native';

import {styles} from './styles';

export const SMALL = require('./images/small.png');

export const LARGE = require('./images/large.jpg');

const EVENTS = ['onLoadStart', 'onLoad', 'onError', 'onLoadEnd'];

// Green once all it expects has happened in this order, and red after anything
// else.
export function Expect({events, children}) {
  const [happened, setHappened] = useState([]);
  const isRight = happened.every((event, index) => event === events[index]);
  const isDone = happened.length === events.length;
  const backgroundColor = !isRight ? '#ff0000' : isDone ? '#00ff00' : '#ffff00';
  const report = event => setHappened(before => [...before, event]);
  return <View style={[styles.square, {backgroundColor}]}>{children(report)}</View>;
}

export function WatchedImage({report, source}) {
  const handlers = EVENTS.map(name => [
    name,
    ({nativeEvent}) => {
      const {source: loaded, error, responseCode = 'reason'} = nativeEvent ?? {};
      const size = loaded && ` ${loaded.width}x${loaded.height}`;
      const details = size ?? (error ? ` ${responseCode}` : '');
      report(name + details);
    },
  ]);
  return <Image source={source} style={styles.tiny} {...Object.fromEntries(handlers)} />;
}

export function MeasuredImage({report, uri, headers}) {
  const latest = useRef(report);
  useEffect(() => {
    const onSize = (width, height) => latest.current(`${width}x${height}`);
    const onError = error =>
      latest.current(error.message.includes('missing') ? 'missing' : `${error}`);
    if (headers) {
      Image.getSizeWithHeaders(uri, headers, onSize, onError);
    } else {
      Image.getSize(uri, onSize, onError);
    }
  }, [uri, headers]);
  return null;
}
