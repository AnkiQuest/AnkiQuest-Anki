SELECT nid,
  did,
  odid,
  CASE
    WHEN queue IN (1, 4) THEN 0
    WHEN queue = 3 THEN 1
    WHEN queue = 2 THEN 2
    ELSE 3
  END AS kind,
  due,
  id
FROM cards
WHERE queue = 0
  OR (
    queue IN (1, 4)
    AND due <= ?2
  )
  OR (
    queue = 3
    AND due <= ?1
  )
  OR (
    queue = 2
    AND REVIEW_DUE
  )
