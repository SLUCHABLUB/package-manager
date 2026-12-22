use itertools::Itertools;
use petgraph::Direction;
use petgraph::acyclic::Acyclic;
use petgraph::acyclic::AcyclicEdgeError;
use petgraph::algo::toposort;
use petgraph::data::Build as _;
use petgraph::data::DataMap;
use petgraph::graph::DiGraph;
use petgraph::graph::EdgeIndex;
use petgraph::graph::NodeIndex;
use petgraph::visit::EdgeRef;
use rapidhash::HashMapExt as _;
use rapidhash::RapidHashMap;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt::Debug;
use std::iter::zip;

// TODO: Make this constructive?
/// An acyclic directed graph with unique nodes and unique per-node-pair edge weights.
pub(crate) struct Dag<Node, Edge> {
    inner: Acyclic<DiGraph<Node, Edge>>,
}

impl<Node, Edge> Dag<Node, Edge> {
    pub(crate) fn new() -> Self {
        Dag {
            inner: Acyclic::new(),
        }
    }
}

impl<Node: Eq, Edge: Eq + 'static> Dag<Node, Edge> {
    pub(crate) fn edge(&self, index: EdgeIndex) -> Option<&Edge> {
        self.inner.edge_weight(index)
    }

    pub(crate) fn add_node(&mut self, node: Node) -> NodeIndex {
        match self.index_of_node(&node) {
            Some(existing) => existing,
            None => self.inner.add_node(node),
        }
    }

    pub(crate) fn try_add_node(&mut self, node: Node) -> Result<NodeIndex, NodeIndex> {
        match self.index_of_node(&node) {
            Some(existing) => Err(existing),
            None => Ok(self.inner.add_node(node)),
        }
    }

    pub(crate) fn add_edge(
        &mut self,
        from: NodeIndex,
        to: NodeIndex,
        edge: Edge,
    ) -> Result<(), AcyclicEdgeError<NodeIndex>> {
        if !self.has_edge(from, to, &edge) {
            self.inner.try_add_edge(from, to, edge).map(|_| ())?;
        }

        Ok(())
    }

    pub(crate) fn filter_map_edges<NewEdge>(
        self,
        mut function: impl FnMut(Edge) -> Option<NewEdge>,
    ) -> Dag<Node, NewEdge>
    where
        NewEdge: 'static,
    {
        Dag {
            inner: Acyclic::try_from_graph(
                self.inner
                    .into_inner()
                    .filter_map_owned(|_index, node| Some(node), |_index, edge| function(edge)),
            )
            .expect("removing edges should not introduce cycles"),
        }
    }

    pub(crate) fn try_add_edge(
        &mut self,
        from: NodeIndex,
        to: NodeIndex,
        edge: Edge,
    ) -> Result<(), AddEdgeError> {
        if self.has_edge(from, to, &edge) {
            return Err(AddEdgeError::AlredyAdded);
        }

        self.inner
            .try_add_edge(from, to, edge)
            .map(|_| ())
            .map_err(|_| AddEdgeError::WouldCycle)?;

        Ok(())
    }

    fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.inner.node_weights()
    }

    pub(crate) fn node_indexes(&self) -> impl Iterator<Item = NodeIndex> {
        self.inner.node_indices()
    }

    fn indexed_nodes(&self) -> impl Iterator<Item = (NodeIndex, &Node)> {
        zip(self.node_indexes(), self.nodes())
    }

    pub(crate) fn into_nodes_and_edges(
        self,
    ) -> (impl Iterator<Item = Node>, impl Iterator<Item = Edge>) {
        let (nodes, edges) = self.inner.into_inner().into_nodes_edges();

        (
            nodes.into_iter().map(|node| node.weight),
            edges.into_iter().map(|edge| edge.weight),
        )
    }

    pub(crate) fn recursive_map<NewNode>(
        self,
        mut function: impl FnMut(Node, ChildIterator<Edge, NewNode>) -> NewNode,
    ) -> Dag<NewNode, Edge>
    where
        Edge: Sync,
        NewNode: Eq + Send + Sync,
    {
        // We need to collect here to not capture the DAG.
        let indexes = self
            .indexes_bottom_up()
            .map(|index| (index, self.child_indexes(index).collect_vec()))
            .collect_vec();

        let (nodes, edges) = self.inner.into_inner().into_nodes_edges();

        let mut nodes = nodes
            .into_iter()
            .map(|node| node.weight)
            .map(Some)
            .collect_vec();

        let mut new_nodes = (0..nodes.len()).map(|_| None).collect_vec();

        for (index, children) in indexes {
            let node = nodes
                .get_mut(index.index())
                .expect("the indexes should not be invalidated")
                .take()
                .expect("the node should not be taken yet due to the iteration order");

            let mut children = children.into_iter().map(|(edge, node)| {
                (
                    &edges
                        .get(edge.index())
                        .expect("the indexes should not be invalidated")
                        .weight,
                    new_nodes
                        .get(node.index())
                        .expect("the indexes should not be invalidated")
                        .as_ref()
                        .expect("the node should exist due to the iteration order"),
                )
            });
            let children = ChildIterator(&mut children);

            let new_node = function(node, children);

            *new_nodes
                .get_mut(index.index())
                .expect("the indexes should not be invalidated") = Some(new_node);
        }

        let mut dag = Dag::new();

        for node in new_nodes {
            let node = node.expect("all nodes should have been mapped");

            dag.add_node(node);
        }

        for edge in edges {
            let from = edge.source();
            let to = edge.target();
            let edge = edge.weight;

            dag.add_edge(from, to, edge)
                .expect("since the edges haven't moved they should no cycle");
        }

        dag
    }

    pub(crate) fn try_map<NewNode, Error>(
        self,
        mut function: impl FnMut(Node) -> Result<NewNode, Error>,
    ) -> Result<Dag<NewNode, Edge>, Error>
    where
        NewNode: Eq,
    {
        let (nodes, edges) = self.inner.into_inner().into_nodes_edges();

        let mut new = Dag::new();

        for node in nodes {
            let node = node.weight;

            let new_node = function(node)?;

            new.add_node(new_node);
        }

        for edge in edges {
            let from = edge.source();
            let to = edge.target();
            let edge = edge.weight;

            new.add_edge(from, to, edge)
                .expect("since the edges haven't moved they should no cycle");
        }

        Ok(new)
    }

    /// Walks a `Dag` by visiting all children of a node before it.
    /// The function at each node gets the result from its children.
    /// The returned iterator is over the results of the root nodes.
    pub(crate) fn try_reduce_leaves<Output, Error>(
        self,
        mut function: impl FnMut(Node, ChildIterator<Edge, Output>) -> Result<Output, Error>,
    ) -> Result<impl Iterator<Item = Output> + Send, Error>
    where
        Edge: Sync,
        Output: Send + Sync,
    {
        let mut outputs = RapidHashMap::new();

        let roots = self.root_indexes().collect_vec();

        // We need to collect here to not capture the DAG.
        let indexes = self
            .indexes_bottom_up()
            .map(|index| (index, self.child_indexes(index).collect_vec()))
            .collect_vec();

        let (nodes, edges) = self.into_nodes_and_edges();
        let mut nodes = nodes.map(Some).collect_vec();
        let edges = edges.collect_vec();

        for (index, children) in indexes {
            let node = nodes
                .get_mut(index.index())
                .expect("the indexes should not be invalidated")
                .take()
                .expect("the node should not be taken yet due to the iteration order");

            let mut children = children
                .into_iter()
                .map(|(edge, child)| (&edges[edge.index()], &outputs[&child]));
            let children = ChildIterator(&mut children);

            let result = function(node, children)?;

            outputs.insert(index, result);
        }

        Ok(roots
            .into_iter()
            .map(|root| {
                outputs
                    .remove(&root)
                    .expect("the value should not have been taken yet")
            })
            .collect_vec()
            .into_iter())
    }

    fn parent_count(&self, node: NodeIndex) -> usize {
        self.inner.edges_directed(node, Direction::Incoming).count()
    }

    fn root_indexes(&self) -> impl Iterator<Item = NodeIndex> {
        self.node_indexes()
            .filter(|&node| self.parent_count(node) == 0)
    }

    pub(crate) fn child_indexes(
        &self,
        index: NodeIndex,
    ) -> impl Iterator<Item = (EdgeIndex, NodeIndex)> {
        self.inner
            .edges_directed(index, Direction::Outgoing)
            .map(move |edge| {
                let (parent, child) = self
                    .inner
                    .edge_endpoints(edge.id())
                    .expect("the edge should have endpoints");

                debug_assert_eq!(index, parent);

                (edge.id(), child)
            })
    }

    pub(crate) fn children(&self, index: NodeIndex) -> impl Iterator<Item = (&Edge, &Node)> {
        self.child_indexes(index).map(|(edge_index, node_index)| {
            (
                self.inner
                    .edge_weight(edge_index)
                    .expect("the index should be valid"),
                self.inner
                    .node_weight(node_index)
                    .expect("the index should be valid"),
            )
        })
    }

    fn has_edge(&self, from: NodeIndex, to: NodeIndex, edge: &Edge) -> bool {
        self.inner
            .edges_connecting(from, to)
            .map(|connection| connection.weight())
            .contains(edge)
    }

    // TODO: Use usize for indexes?
    fn index_of_node(&self, node: &Node) -> Option<NodeIndex> {
        self.inner
            .node_weights()
            .position(|other| other == node)
            .map(NodeIndex::new)
    }

    fn indexes_bottom_up(&self) -> impl Iterator<Item = NodeIndex> {
        // This seems to be for optimising graph traversal. I don't know why this is mandatory.
        let workspace = None;

        // This is top down.
        let topological_order =
            toposort(&self.inner, workspace).expect("acyclic graphs should not have cycles");

        topological_order.into_iter().rev()
    }
}

impl<Node, Edge> Debug for Dag<Node, Edge>
where
    Node: Ord + Debug,
    Edge: Ord + Debug + 'static,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.indexed_nodes()
            .map(|(index, node)| {
                let mut children_by_edge = BTreeMap::<&Edge, BTreeSet<&Node>>::new();

                for (edge, child) in self.children(index) {
                    let children = children_by_edge.entry(edge).or_default();

                    children.insert(child);
                }

                (node, children_by_edge)
            })
            .collect::<BTreeMap<_, _>>()
            .fmt(f)
    }
}

pub(crate) enum AddEdgeError {
    AlredyAdded,
    WouldCycle,
}

pub struct ChildIterator<'graph, Edge, Node>(
    &'graph mut (dyn Iterator<Item = (&'graph Edge, &'graph Node)> + Send),
);

impl<'graph, Edge, Node> Iterator for ChildIterator<'graph, Edge, Node> {
    type Item = (&'graph Edge, &'graph Node);

    fn next(&mut self) -> Option<(&'graph Edge, &'graph Node)> {
        let ChildIterator(inner) = self;

        inner.next()
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use indoc::indoc;
    use pretty_assertions::assert_eq;

    #[track_caller]
    fn assert_len<Node, Edge>(dag: &Dag<Node, Edge>, nodes: usize, edges: usize) {
        assert_eq!(dag.inner.raw_nodes().len(), nodes, "node count");
        assert_eq!(dag.inner.raw_edges().len(), edges, "edge count");
    }

    #[track_caller]
    fn assert_debug(dag: &dyn Debug, expected: &str) {
        assert_eq!(format!("{dag:#?}\n"), expected);
    }

    #[test]
    fn add_node() {
        let mut dag = Dag::<&str, &str>::new();

        assert_len(&dag, 0, 0);

        dag.add_node("cargo");

        assert_len(&dag, 1, 0);

        dag.add_node("libc");

        assert_len(&dag, 2, 0);
    }

    #[test]
    fn add_edge() {
        let expected = indoc! {r#"
            {
                "cargo": {
                    "runtime": {
                        "libc",
                    },
                },
                "libc": {},
            }
        "#};

        let mut dag = Dag::<&str, &str>::new();

        let cargo = dag.add_node("cargo");
        let libc = dag.add_node("libc");

        assert_len(&dag, 2, 0);

        dag.add_edge(cargo, libc, "runtime").unwrap();

        assert_len(&dag, 2, 1);

        assert_debug(&dag, expected);

        dag.add_edge(libc, cargo, "oh no").unwrap_err();

        assert_debug(&dag, expected);
    }

    fn operations() -> Dag<&'static str, &'static str> {
        let mut operations = Dag::<&str, &str>::new();

        let plus = operations.add_node("+");
        let minus = operations.add_node("-");
        let times = operations.add_node("*");
        let division = operations.add_node("/");
        let exponentiation = operations.add_node("^");

        operations.add_edge(times, plus, "goes before").unwrap();
        operations.add_edge(times, minus, "goes before").unwrap();
        operations
            .add_edge(exponentiation, division, "goes before")
            .unwrap();

        operations
            .add_edge(division, times, "goes before (or things get freaky)")
            .unwrap();

        assert_len(&operations, 5, 4);

        operations
    }

    #[test]
    fn debug() {
        assert_debug(
            &operations(),
            indoc! {r#"
                {
                    "*": {
                        "goes before": {
                            "+",
                            "-",
                        },
                    },
                    "+": {},
                    "-": {},
                    "/": {
                        "goes before (or things get freaky)": {
                            "*",
                        },
                    },
                    "^": {
                        "goes before": {
                            "/",
                        },
                    },
                }
            "#},
        );
    }

    #[test]
    #[expect(
        clippy::format_collect,
        reason = "easier to read; performance does not matter in tests"
    )]
    fn recursive_map() {
        let dag = operations();

        let mapped = dag.recursive_map(|node, children| {
            format!(
                "{node}{}",
                children
                    .map(|(edge, child)| format!(" {edge} {child}"))
                    .collect::<String>()
            )
        });

        assert_debug(
            &mapped,
            indoc! {r#"
                {
                    "* goes before - goes before +": {
                        "goes before": {
                            "+",
                            "-",
                        },
                    },
                    "+": {},
                    "-": {},
                    "/ goes before (or things get freaky) * goes before - goes before +": {
                        "goes before (or things get freaky)": {
                            "* goes before - goes before +",
                        },
                    },
                    "^ goes before / goes before (or things get freaky) * goes before - goes before +": {
                        "goes before": {
                            "/ goes before (or things get freaky) * goes before - goes before +",
                        },
                    },
                }
            "#},
        );
    }
}
