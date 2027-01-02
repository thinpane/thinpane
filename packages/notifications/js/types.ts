export enum NotificationPriority {
  MIN = 'min',
  LOW = 'low',
  DEFAULT = 'default',
  HIGH = 'high',
  /** Stays on the screen until the user has seen it, on most desktops. */
  MAX = 'max',
}

export interface NotificationContentInput {
  title?: string | null;
  /** Plain text. */
  body?: string | null;
  /** What the app wants to know of it later. It has to work as JSON. */
  data?: Record<string, unknown>;
  /** Without it, the desktop decides. */
  sound?: boolean | 'default';
  /** The address of a file, which starts with `file://`. */
  image?: string;
  priority?: `${NotificationPriority}`;
  /** Has the buttons of this category. */
  categoryIdentifier?: string | null;
}

export interface NotificationContent extends NotificationContentInput {
  title: string | null;
  body: string | null;
  data: Record<string, unknown>;
  categoryIdentifier: string | null;
}

export interface NotificationRequestInput {
  /** Replaces the notification that has the same one. By default, each gets another. */
  identifier?: string;
  content: NotificationContentInput;
  /** Shows it at once, which is all that works. */
  trigger: null;
}

export interface NotificationRequest {
  identifier: string;
  content: NotificationContent;
  trigger: null;
}

export interface Notification {
  /** When it was shown, like `Date.now()`. */
  date: number;
  request: NotificationRequest;
}

/** A button. */
export interface NotificationAction {
  /** What the app knows it by. */
  identifier: string;
  buttonTitle: string;
  options?: {
    /** Whether it also brings the app to the front, which is the default. */
    opensAppToForeground?: boolean;
  };
}

/** Buttons that notifications can have. */
export interface NotificationCategory {
  identifier: string;
  actions: NotificationAction[];
}

/** What the user did with a notification. */
export interface NotificationResponse {
  notification: Notification;
  /** The button's, or `DEFAULT_ACTION_IDENTIFIER` for a click elsewhere. */
  actionIdentifier: string;
}

export enum PermissionStatus {
  GRANTED = 'granted',
  DENIED = 'denied',
  UNDETERMINED = 'undetermined',
}

export interface NotificationPermissionsStatus {
  status: PermissionStatus;
  granted: boolean;
  /** Whether asking can change something. */
  canAskAgain: boolean;
  expires: 'never';
}
