const REASON = "The clipboard isn't supported yet.";

export default {
  getString: () => Promise.reject(new Error(REASON)),
  setString: () => console.error(REASON),
};
