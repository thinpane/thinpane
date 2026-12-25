// React Native's own only knows the names on iOS and Android. These are iOS's, like
// what the numbers mean: how much of the speed is left after each millisecond.

const RATES = {normal: 0.998, fast: 0.99};

export default function processDecelerationRate(rate) {
  return RATES[rate] ?? rate;
}
