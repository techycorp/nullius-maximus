// What each declaration holds, kept beside its public object: the public
// object is what users pass around (identity is the object, writer's call
// 4); the record is what the runner and the plain data read.
/** A declaration's integer key, given when it is declared (writer's call 4). */
let lastKey = 0;
export const nextKey = () => ++lastKey;
const records = new WeakMap();
/** Keeps `record` as the record of the public object `made`, and returns `made`. */
export const recorded = (made, record) => {
    records.set(made, record);
    return made;
};
/** The record of a value nmax made; undefined for anything else. */
export const recordOf = (value) => typeof value === "object" && value !== null ? records.get(value) : undefined;
