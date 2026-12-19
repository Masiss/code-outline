const pattern = /ab+c/gi;
let total = 0;

function classify(value, fallback) {
    if (value == null) {
        return fallback;
    }
    return value;
}

class Service extends Base {
    constructor(limit) {
        this.limit = limit;
    }
    run(value) {
        let result = this.limit;
        try {
            for (let i = 0; i < value; i += 1) {
                if (i % 2 == 0) {
                    result += i;
                } else {
                    continue;
                }
            }
            switch (result) {
                case 0:
                    break;
                default:
                    total = total + 1;
            }
        } catch (err) {
            result = err;
        } finally {
            total = total + 1;
        }
        return result > 0 ? result : fallback;
    }
}

const map = x => x * 2;
const apply = x => { return map(x) + 1; };
const check = pattern.test("abc");
do { total++; } while (total < 3);
