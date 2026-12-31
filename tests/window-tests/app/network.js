import {useEffect, useRef, useState} from 'react';
import {AppRegistry, AppState, Image, TurboModuleRegistry, View} from 'react-native';

import {Expect, LARGE, MeasuredImage, WatchedImage} from './images';
import {styles} from './styles';

const SERVER = TurboModuleRegistry.getEnforcing('Server').address();

// Fills the window with the color that the server at `SERVER` answers with.
function Fetching() {
  const [backgroundColor, setColor] = useState('#ffffff');
  useEffect(() => {
    fetch(SERVER)
      .then(response => response.json())
      .then(({color}) => setColor(color));
  }, []);
  return <View style={{flex: 1, backgroundColor}} />;
}

// Saves in a file, on the server, and then in the file again, once it's closed. It also
// waits for something that the server never answers.
function SavesInSteps() {
  useEffect(() => {
    fetch(`${SERVER}/never`);
    AppState.addEventListener('change', async () => {
      const Notes = TurboModuleRegistry.getEnforcing('Notes');
      await Notes.save('in the file');
      const response = await fetch(SERVER, {method: 'POST', body: 'note'});
      await Notes.save(await response.text());
    });
  }, []);
  return <View style={{flex: 1, backgroundColor: '#ff0000'}} />;
}

function NeverSaves() {
  useEffect(() => {
    TurboModuleRegistry.getEnforcing('Notes').never();
  }, []);
  return <View style={{flex: 1, backgroundColor: '#ff0000'}} />;
}

function WebImage() {
  return <Image source={{uri: `${SERVER}/image`}} style={{flex: 1}} />;
}

// Downloads images before it shows them.
function CachedImages() {
  const [isReady, setIsReady] = useState(false);
  const uri = path => SERVER + path;
  const loaded = ['onLoadStart', 'onLoad 64x48', 'onLoadEnd'];
  const image = (events, path, cache, after) => (
    <Expect events={events}>
      {report => {
        const watch = event => {
          report(event);
          if (event === 'onLoadEnd') {
            after?.(report);
          }
        };
        return <WatchedImage report={watch} source={{uri: uri(path), cache}} />;
      }}
    </Expect>
  );
  const query = async (paths, report) => {
    const found = await Image.queryCache(paths.map(uri));
    report(paths.map(path => found[uri(path)] ?? 'nowhere').join());
  };
  const queryKept = report => query(['/kept', '/old'], report);
  return (
    <View style={styles.window}>
      <Expect events={['true,true,false,failed', 'disk,disk,nowhere']}>
        {report => <PrefetchedImages report={report} query={query} onDone={setIsReady} />}
      </Expect>
      {isReady && image([...loaded, 'disk/memory,disk'], '/kept', 'only-if-cached', queryKept)}
      {isReady && image(['onLoadStart', 'onError reason', 'onLoadEnd'], '/private', 'only-if-cached')}
      {isReady && image(loaded, '/private', 'reload')}
    </View>
  );
}

// Only the last of them is in the window.
function ManyWebImages() {
  return (
    <View style={{height: 100, backgroundColor: '#0000ff', justifyContent: 'flex-end'}}>
      {[...Array(10).keys()].map(index => (
        <Image
          key={index}
          source={{uri: `${SERVER}/${index}`}}
          style={{height: 100, marginTop: 10, flexShrink: 0}}
        />
      ))}
    </View>
  );
}

function PrefetchedImages({report, query, onDone}) {
  const latest = useRef(report);
  useEffect(() => {
    const prefetch = path => Image.prefetch(SERVER + path).catch(() => 'failed');
    Promise.all(['/kept', '/old', '/private', '/missing'].map(prefetch))
      .then(results => latest.current(results.join()))
      .then(() => query(['/kept', '/old', '/private'], latest.current))
      .then(() => onDone(true));
  }, []);
  return null;
}

function WebImages() {
  const [isLoggedIn, setIsLoggedIn] = useState(false);
  useEffect(() => {
    fetch(`${SERVER}/login`).then(() => setIsLoggedIn(true));
  }, []);
  const loaded = ['onLoadStart', 'onLoad 64x48', 'onLoadEnd'];
  const failed = reason => ['onLoadStart', `onError ${reason}`, 'onLoadEnd'];
  // To the app it's another server.
  const slow = `${SERVER.replace('127.0.0.1', 'localhost')}/never`;
  const web = (events, path, headers) => (
    <Expect events={events}>
      {report => <WatchedImage report={report} source={{uri: SERVER + path, headers}} />}
    </Expect>
  );
  return (
    <View style={styles.window}>
      <View style={styles.square}>
        {[...Array(8).keys()].map(index => (
          <Image key={index} source={{uri: `${slow}/${index}`}} style={styles.tiny} />
        ))}
      </View>
      <Expect events={['onLoadStart', 'onLoad 400x300', 'onLoadEnd']}>
        {report => <WatchedImage report={report} source={LARGE} />}
      </Expect>
      {isLoggedIn && web(loaded, '/private', {'X-Name': 'value'})}
      {isLoggedIn && web(loaded, '/moved')}
      {isLoggedIn && web(failed(404), '/missing')}
      {isLoggedIn && web(failed('reason'), '/broken')}
      {isLoggedIn && (
        <Expect events={[...failed(401), ...loaded]}>
          {report => <RenewedImage report={report} />}
        </Expect>
      )}
      <Expect events={['64x48']}>
        {report => <MeasuredImage report={report} uri={`${SERVER}/picture`} />}
      </Expect>
      <Expect events={['64x48']}>
        {report => (
          <MeasuredImage report={report} uri={`${SERVER}/token`} headers={NEW_TOKEN} />
        )}
      </Expect>
      <Expect events={['missing']}>
        {report => <MeasuredImage report={report} uri={`${SERVER}/missing`} />}
      </Expect>
      <Expect events={['0.5 of 1000', '1 of 1000']}>
        {report => <ProgressingImage report={report} />}
      </Expect>
      <Expect events={['onLoadStart', 'onLoad 64x48', 'onLoadEnd', '64x48']}>
        {report => <BlobImage report={report} />}
      </Expect>
      <Image
        source={{uri: `${slow}/last`}}
        defaultSource={{uri: `${SERVER}/picture`}}
        style={styles.square}
      />
    </View>
  );
}

// Shows and then measures an image that it downloaded itself.
function BlobImage({report}) {
  const [blob, setBlob] = useState(null);
  const [isLoaded, setIsLoaded] = useState(false);
  useEffect(() => {
    fetch(`${SERVER}/picture`)
      .then(response => response.blob())
      .then(setBlob);
  }, []);
  if (!blob) {
    return null;
  }
  const uri = URL.createObjectURL(blob);
  const watch = event => {
    report(event);
    setIsLoaded(event === 'onLoadEnd');
  };
  return (
    <>
      <WatchedImage report={watch} source={{uri}} />
      {isLoaded && <MeasuredImage report={report} uri={uri} />}
    </>
  );
}

const NEW_TOKEN = {Authorization: 'new'};

function ProgressingImage({report}) {
  const onProgress = ({nativeEvent: {progress, loaded, total}}) =>
    report(loaded === progress * total ? `${progress} of ${total}` : 'wrong');
  const source = {uri: `${SERVER}/halves`};
  return <Image source={source} onProgress={onProgress} style={styles.tiny} />;
}

// Gets a new token when the old one is refused.
function RenewedImage({report}) {
  const [token, setToken] = useState('old');
  const watch = event => {
    report(event);
    if (event === 'onError 401') {
      setToken('new');
    }
  };
  const source = {uri: `${SERVER}/token`, headers: {Authorization: token}};
  return <WatchedImage report={watch} source={source} />;
}

AppRegistry.registerComponent('NeverSaves', () => NeverSaves);
AppRegistry.registerComponent('SavesInSteps', () => SavesInSteps);
AppRegistry.registerComponent('ManyWebImages', () => ManyWebImages);
AppRegistry.registerComponent('Fetching', () => Fetching);
AppRegistry.registerComponent('WebImage', () => WebImage);
AppRegistry.registerComponent('WebImages', () => WebImages);
AppRegistry.registerComponent('CachedImages', () => CachedImages);
