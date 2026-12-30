Feature: Cart

  Scenario: A single item costs what its price says
    Given I open the shop
    When I add the Coffee mug
    Then the total is €12.50
