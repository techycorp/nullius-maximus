// A stand-in for a consumer's library: a probe that crashes two frames
// inside it, so a red run's backtrace shows frames beyond its place.
const refuse = (text: string): never => {
  throw new TypeError(`not a number: ${text}`);
};

export const strictNumber = (text: string): number => (/^\d+$/.test(text) ? Number(text) : refuse(text));
