import {createContext, useContext, useMemo, useState, type ReactNode} from 'react';
import {TurboModuleRegistry, View, type TurboModule, type ViewProps} from 'react-native';

interface Spec extends TurboModule {
  copy(text: string): void;
  /** Lets the middle mouse button paste it. */
  share(text: string): void;
}

const Selection = TurboModuleRegistry.getEnforcing<Spec>('ThinpaneSelection');

export interface SelectionList<Item> {
  /** All rows of the list, in the order they're read. */
  data: readonly Item[];
  /** The `id` of an item's `SelectionItem`. */
  keyExtractor: (item: Item, index: number) => string;
  /** What's copied for a row that's selected as a whole. With null, it's left out. */
  getItemText: (item: Item, index: number) => string | null;
}

type NoList = {[Name in keyof SelectionList<unknown>]?: undefined};

export type SelectionAreaProps<Item> = ViewProps & (SelectionList<Item> | NoList);

export interface SelectionItemProps extends ViewProps {
  /** What `keyExtractor` returns for the item. */
  id: string;
}

/** What's selected in a list. Without a first or last row, it goes on up to that end. */
interface CopyRowsEvent {
  nativeEvent: {
    first: string | null;
    /** What's selected in the first one. */
    before: string;
    last: string | null;
    after: string;
    isShared: boolean;
  };
}

interface RowsUnmountedEvent {
  nativeEvent: {ids: string[]};
}

type Indexes = ReadonlyMap<string, number>;

/** Where the rows of the list are, by their keys. */
const RowsContext = createContext<Indexes | null>(null);

const toRow = (indexes: Indexes, id: string) => ({id, index: indexes.get(id) ?? -1});

/**
 * A view in which the mouse can select across several `Text`s that are `selectable`. Elsewhere,
 * each one is selected by itself.
 *
 * Texts are copied from top to bottom, with a line break between them, or a tab if they're side
 * by side.
 *
 * Lists only mount the rows around those in view. To select across all of them, give this the
 * list's data, and put each row in a `SelectionItem`.
 */
export function SelectionArea<Item>(props: SelectionAreaProps<Item>): ReactNode {
  if (props.data) {
    return <ListArea {...props} />;
  }
  // Only native code knows it, not the types of `View`.
  const area = {selectionRole: 'area'};
  return (
    <RowsContext value={null}>
      <View {...props} {...area} />
    </RowsContext>
  );
}

function ListArea<Item>({
  data,
  keyExtractor,
  getItemText,
  ...props
}: ViewProps & SelectionList<Item>) {
  const indexes = useMemo(
    () => new Map(data.map((item, index) => [keyExtractor(item, index), index])),
    [data, keyExtractor],
  );
  // Where the selection starts or ends. Native code can't see where these are.
  const [unmounted, setUnmounted] = useState<string[]>([]);

  const onCopyRows = ({nativeEvent}: CopyRowsEvent) => {
    const {first, before, last, after, isShared} = nativeEvent;
    const start = first == null ? -1 : indexes.get(first);
    const end = last == null ? data.length : indexes.get(last);
    // They may have just been removed.
    if (start == null || end == null) {
      return;
    }
    const between = data
      .slice(start + 1, end)
      .map((item, index) => getItemText(item, start + 1 + index));
    const all = [first == null ? null : before, ...between, last == null ? null : after];
    const text = all.filter(text => text != null).join('\n');
    if (isShared) {
      Selection.share(text);
    } else {
      Selection.copy(text);
    }
  };

  const area = {
    selectionRole: 'list',
    selectionRows: unmounted.map(id => toRow(indexes, id)),
    onCopyRows,
    onRowsUnmounted: ({nativeEvent}: RowsUnmountedEvent) => setUnmounted(nativeEvent.ids),
  };
  return (
    <RowsContext value={indexes}>
      <View {...props} {...area} />
    </RowsContext>
  );
}

/** A row of a list in a `SelectionArea` that has the list's `data`. */
export function SelectionItem({id, ...props}: SelectionItemProps): ReactNode {
  const indexes = useContext(RowsContext);
  const row = indexes && {selectionRole: 'row', selectionRows: [toRow(indexes, id)]};
  return <View {...props} {...row} />;
}
