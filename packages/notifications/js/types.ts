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
}

export interface NotificationContent extends NotificationContentInput {
  title: string | null;
  body: string | null;
  data: Record<string, unknown>;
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
