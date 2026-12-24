// The app is always active for now, also while its window is hidden.

export default {
  getConstants: () => ({initialAppState: 'active'}),
  getCurrentAppState: onState => onState({app_state: 'active'}),
};
