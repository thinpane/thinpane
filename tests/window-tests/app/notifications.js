import {useEffect, useState} from 'react';
import {AppRegistry, Button, DevSettings, Text, View} from 'react-native';
import * as Notifications from '@thinpane/notifications';

function show(content, identifier) {
  return Notifications.scheduleNotificationAsync({identifier, content, trigger: null});
}

async function presented() {
  const notifications = await Notifications.getPresentedNotificationsAsync();
  const texts = notifications.map(
    ({request: {content}}) => `${content.title} ${JSON.stringify(content.data)}`,
  );
  return texts.join(', ') || 'none';
}

const CATEGORIES = [
  {
    identifier: 'message',
    actions: [
      {identifier: 'open', buttonTitle: 'Open'},
      {identifier: 'read', buttonTitle: 'Read', options: {opensAppToForeground: false}},
      // Desktops know a click outside the buttons by this.
      {identifier: 'default', buttonTitle: 'Other'},
    ],
  },
];

const ACTIONS = {
  Permission: async () => (await Notifications.requestPermissionsAsync()).status,
  Full: async () => {
    const identifier = await show({
      title: 'Full <b>',
      body: '1 < 2 &amp; <b>plain</b>',
      data: {chat: 7},
      sound: true,
      image: 'file:///tmp/a%20picture.png',
      priority: 'max',
    });
    return typeof identifier;
  },
  Silent: () => show({title: 'Silent', sound: false, priority: 'low'}, 'silent'),
  // The last one stays.
  Replace: async () => {
    show({title: 'Old'}, 'same');
    return show({title: 'New', body: 'text'}, 'same');
  },
  Dismiss: async () => String(await Notifications.dismissNotificationAsync('same')),
  'Dismiss all': async () => String(await Notifications.dismissAllNotificationsAsync()),
  Presented: presented,
  // The app hears of it slightly later than the test.
  'Wait for one': async () => {
    while ((await Notifications.getPresentedNotificationsAsync()).length > 1) {
      await new Promise(resolve => setTimeout(resolve, 10));
    }
    return presented();
  },
  Categories: async () => {
    await Notifications.setNotificationCategoriesAsync([{identifier: 'old', actions: []}]);
    await Notifications.setNotificationCategoriesAsync(CATEGORIES);
    const categories = await Notifications.getNotificationCategoriesAsync();
    return categories.map(({identifier}) => identifier).join();
  },
  Message: () => show({title: 'Message', data: {chat: 7}, categoryIdentifier: 'message'}, 'message'),
  'Unknown category': () => show({title: 'Unknown', categoryIdentifier: 'old'}, 'unknown'),
  'Text button': () =>
    Notifications.setNotificationCategoriesAsync([
      {identifier: 'text', actions: [{identifier: 'a', buttonTitle: 'A', textInput: {}}]},
    ]),
  Reload: () => DevSettings.reload(),
  Later: () =>
    Notifications.scheduleNotificationAsync({content: {title: 'Later'}, trigger: {seconds: 1}}),
  'Web image': () => show({image: 'https://example.com/a.png'}),
  'Own sound': () => show({sound: 'a.wav'}),
};

function NotificationsApp() {
  const [results, setResults] = useState([]);
  const run = async name => {
    let result;
    try {
      result = await ACTIONS[name]();
    } catch (error) {
      result = error.message.split(',')[0];
    }
    setResults(old => [...old, `${name}: ${result}`]);
  };
  useEffect(() => {
    const subscription = Notifications.addNotificationResponseReceivedListener(
      ({actionIdentifier, notification: {request}}) => {
        const isDefault = actionIdentifier === Notifications.DEFAULT_ACTION_IDENTIFIER;
        const action = isDefault ? 'itself' : actionIdentifier;
        const {data} = request.content;
        setResults(old => [
          ...old,
          `Clicked: ${request.identifier} ${JSON.stringify(data)} ${action}`,
        ]);
      },
    );
    return () => subscription.remove();
  }, []);
  return (
    <View>
      {Object.keys(ACTIONS).map(name => (
        <Button key={name} title={name} onPress={() => run(name)} />
      ))}
      {results.map((result, index) => (
        <Text key={index}>{`${index + 1}. ${result}`}</Text>
      ))}
    </View>
  );
}

AppRegistry.registerComponent('Notifications', () => NotificationsApp);
