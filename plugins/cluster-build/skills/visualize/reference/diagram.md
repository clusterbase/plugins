For an editable grid, use the returned source folder as the shell working directory. Run `ccp visualize content .` to read the current content and revision. Send the complete graph JSON on stdin to `ccp visualize content . --part diagram --revision REV`, replacing REV with the revision you read. On conflict, reread and reapply your change. Check the returned content for the requested nodes and connections before calling the diagram ready.

Minimal connected graph (replace these labels and positions with the actual subject):

```json
{"name":"Flow","nodes":[{"id":"a","type":"box","position":{"x":40,"y":60},"data":{"label":"Input"}},{"id":"b","type":"box","position":{"x":300,"y":60},"data":{"label":"Output"}}],"edges":[{"id":"a-b","source":"a","target":"b"}]}
```

For physical placement, arrange parts as they appear in the user's reference, label the endpoints, and distinguish observed positions from assumptions. For a group, place its figure node (width, height, data.label) before children that reference its id via parentId.
