from total import total


def test_an_empty_list_totals_zero():
    assert total([]) == 0


def test_total_includes_every_price():
    assert total([10, 20, 12.5]) == 42.5
