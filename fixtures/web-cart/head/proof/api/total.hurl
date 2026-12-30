GET {{host}}/api/total?prices=10,20,12.5
HTTP 200
[Asserts]
jsonpath "$.total" == 42.5
