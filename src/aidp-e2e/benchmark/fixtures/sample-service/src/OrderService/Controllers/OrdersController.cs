using Microsoft.AspNetCore.Mvc;
using OrderService.Models;
using OrderService.Services;

namespace OrderService.Controllers;

[ApiController]
[Route("orders")]
public class OrdersController : ControllerBase
{
    private readonly IOrderRepository _repo;
    private readonly AmountParser _parser;

    public OrdersController(IOrderRepository repo, AmountParser parser)
    {
        _repo = repo;
        _parser = parser;
    }

    [HttpGet("{id}")]
    public ActionResult<Order> Get(string id)
    {
        var o = _repo.GetById(id);
        return o is null ? NotFound() : Ok(o);
    }

    [HttpPost]
    public ActionResult<Order> Create([FromBody] CreateOrderRequest req)
    {
        var amt = _parser.Parse(req.Amount);
        var order = new Order(Guid.NewGuid().ToString(), req.CustomerId, amt, req.Currency, "pending");
        _repo.Save(order);
        return CreatedAtAction(nameof(Get), new { id = order.Id }, order);
    }
}

public record CreateOrderRequest(string CustomerId, string Amount, string Currency);
