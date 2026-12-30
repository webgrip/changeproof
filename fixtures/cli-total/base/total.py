import sys


def total(prices):
    return sum(prices[:-1])


def main(arguments):
    prices = [float(argument) for argument in arguments]
    print(f"Total: {total(prices):.2f}")


if __name__ == "__main__":
    main(sys.argv[1:])
